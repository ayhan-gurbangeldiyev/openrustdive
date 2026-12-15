//! Portable, fail-closed runtime for a single, application-owned test control.
#![forbid(unsafe_code)]

use std::time::{Duration, Instant};

pub mod ports;
pub mod registry;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const FIXTURE_ID: &str = "openrustdive.fixture.task";
const TTL: Duration = Duration::from_secs(15);

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Task {
    Open,
    Complete,
}

impl Task {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Complete => "Complete",
        }
    }
}

/// No arbitrary payloads, shell, app identifiers or coordinates in the live action set.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Action {
    SetFixture(Task),
    Stop,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Denial {
    Unsupported,
    Sensitive,
    WrongTarget,
    Stale,
    NoChange,
    NoPreview,
    Stopped,
    Verification,
    Unavailable,
}

use std::cell::Cell;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, Ordering::SeqCst},
};

// Private process-local serials. No PID, AX label or caller-supplied integer is an identity.
fn serial() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(SeqCst, SeqCst, |n| n.checked_add(1))
        .expect("identity space exhausted")
}
macro_rules! identity {
    ($($name:ident),+) => {$(
        #[derive(Clone,Copy,PartialEq,Eq)]
        struct $name(u64);
    )+};
}
identity!(
    TargetId,
    ProcessInstance,
    WindowId,
    ElementId,
    SessionId,
    PermissionGeneration,
    Generation
);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    target: TargetId,
    process: ProcessInstance,
    window: WindowId,
    element: ElementId,
    permission: PermissionGeneration,
}

/// Create once for each retained window and control pair. Never transfer to a replacement.
pub struct Binding(Cell<Identity>);
impl Default for Binding {
    fn default() -> Self {
        static PROCESS: OnceLock<ProcessInstance> = OnceLock::new();
        Self(Cell::new(Identity {
            target: TargetId(serial()),
            process: *PROCESS.get_or_init(|| ProcessInstance(serial())),
            window: WindowId(serial()),
            element: ElementId(serial()),
            permission: PermissionGeneration(serial()),
        }))
    }
}
impl Binding {
    pub fn invalidate_permission(&self) {
        self.0.set(Identity {
            permission: PermissionGeneration(serial()),
            ..self.0.get()
        });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Revision(u64);
impl Revision {
    pub fn next(self) -> Result<Self, Denial> {
        self.0.checked_add(1).map(Self).ok_or(Denial::Verification)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Observation {
    pub state: Task,
    pub revision: Revision,
    pub sensitive: bool,
    pub owned: bool,
}

pub trait Accessibility {
    fn binding(&self) -> &Binding;
    fn observe(&self) -> Result<Observation, Denial>;
}

/// Trusted adapters redeem exactly once immediately before the local setter.
pub trait ActionExecutor: Accessibility {
    fn apply(&self, grant: Grant<'_>) -> Result<(), Denial>;
}

struct Deadline(Instant);

/// Move-only ticket. Queued work must carry its original ticket, never fetch the latest one.
pub struct Approval {
    identity: Identity,
    session: SessionId,
    generation: Generation,
    before: Observation,
    desired: Task,
    expires: Deadline,
}
impl Approval {
    pub fn desired(&self) -> Task {
        self.desired
    }
}

/// Zero is terminal. Advancing the generation revokes outstanding work on any thread.
#[derive(Clone)]
pub struct Cancellation(Arc<AtomicU64>);
impl Cancellation {
    pub fn stop(&self) {
        self.0.store(0, SeqCst);
    }
    pub fn revoke(&self) {
        let _ = self.0.try_update(SeqCst, SeqCst, |n| {
            (n != 0).then(|| n.checked_add(1).unwrap_or(0))
        });
    }
    fn generation(&self) -> Result<Generation, Denial> {
        match self.0.load(SeqCst) {
            0 => Err(Denial::Stopped),
            n => Ok(Generation(n)),
        }
    }
}

/// Cannot be constructed publicly, cloned or retained past the dispatch call.
pub struct Grant<'a> {
    session: &'a Session,
    ticket: &'a Approval,
    dispatched: &'a Cell<bool>,
}
impl Grant<'_> {
    pub fn redeem(self, binding: &Binding) -> Result<Task, Denial> {
        self.session.validate(self.ticket, binding)?;
        let n = self.ticket.generation.0;
        let next = n.checked_add(1).ok_or(Denial::Stale)?;
        // Linearization point. Stop after this point cannot retract a started write.
        self.session
            .cancel
            .0
            .compare_exchange(n, next, SeqCst, SeqCst)
            .map_err(|v| {
                if v == 0 {
                    Denial::Stopped
                } else {
                    Denial::Stale
                }
            })?;
        self.dispatched.set(true);
        Ok(self.ticket.desired)
    }
}

#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum Outcome {
    RejectedBeforeDispatch(Denial),
    AppliedAndVerified(Task, Duration),
    AppliedButUnverified,
    OutcomeUnknown,
}

pub trait Planner {
    fn decide(&self, command: &str, context: Observation) -> Result<Action, Denial>;
}

pub struct Offline;
impl Planner for Offline {
    fn decide(&self, command: &str, _: Observation) -> Result<Action, Denial> {
        match command {
            "complete task" => Ok(Action::SetFixture(Task::Complete)),
            "reopen task" => Ok(Action::SetFixture(Task::Open)),
            _ => Err(Denial::Unsupported),
        }
    }
}

pub trait SafetyPolicy {
    fn check(&self, observation: Observation) -> Result<(), Denial>;
}

pub struct Session {
    id: SessionId,
    cancel: Cancellation,
    busy: Cell<bool>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            id: SessionId(serial()),
            cancel: Cancellation(Arc::new(AtomicU64::new(1))),
            busy: Cell::new(false),
        }
    }
}
impl SafetyPolicy for Session {
    fn check(&self, observation: Observation) -> Result<(), Denial> {
        if self.is_stopped() {
            return Err(Denial::Stopped);
        }
        if !observation.owned {
            return Err(Denial::WrongTarget);
        }
        if observation.sensitive {
            return Err(Denial::Sensitive);
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Trace {
    pub observation: Duration,
    pub planning: Duration,
    pub validation: Duration,
    pub total: Duration,
}

impl Session {
    pub fn cancellation(&self) -> Cancellation {
        self.cancel.clone()
    }
    pub fn stop(&self) {
        self.cancel.stop()
    }
    pub fn cancel(&self) {
        self.cancel.revoke()
    }
    pub fn is_stopped(&self) -> bool {
        self.cancel.generation().is_err()
    }

    fn validate(&self, p: &Approval, binding: &Binding) -> Result<(), Denial> {
        let generation = self.cancel.generation()?;
        if p.session != self.id || p.generation != generation || Instant::now() >= p.expires.0 {
            return Err(Denial::Stale);
        }
        if binding.0.get() != p.identity {
            return Err(Denial::WrongTarget);
        }
        Ok(())
    }

    /// Preview is read-only. A replacement command invalidates the old preview even on error.
    pub fn preview(
        &self,
        command: &str,
        target: &impl Accessibility,
        planner: &impl Planner,
    ) -> Result<(Approval, Trace), Denial> {
        self.cancel();
        if command == "stop" {
            self.stop();
        }
        if self.is_stopped() {
            return Err(Denial::Stopped);
        }
        if command.is_empty() || command.len() > 64 || command.chars().any(char::is_control) {
            return Err(Denial::Unsupported);
        }
        let start = Instant::now();
        if self.busy.get() {
            return Err(Denial::Unavailable);
        }
        let generation = self.cancel.generation()?;
        let identity = target.binding().0.get();
        let before = target.observe()?;
        self.check(before)?;
        let observed = Instant::now();
        let proposal = planner.decide(command, before)?;
        let decided = Instant::now();
        let Action::SetFixture(desired) = proposal else {
            self.stop();
            return Err(Denial::Stopped);
        };
        if Offline.decide(command, before)? != proposal {
            return Err(Denial::Unsupported);
        }
        if desired == before.state {
            return Err(Denial::NoChange);
        }
        if start.elapsed() >= TTL {
            return Err(Denial::Stale);
        }

        let ticket = Approval {
            identity,
            session: self.id,
            generation,
            before,
            desired,
            expires: Deadline(start.checked_add(TTL).ok_or(Denial::Stale)?),
        };
        self.validate(&ticket, target.binding())?;
        Ok((
            ticket,
            Trace {
                observation: observed.duration_since(start),
                planning: decided.duration_since(observed),
                validation: decided.elapsed(),
                total: start.elapsed(),
            },
        ))
    }

    fn recheck(
        &self,
        p: &Approval,
        command: &str,
        target: &impl Accessibility,
    ) -> Result<Revision, Denial> {
        self.validate(p, target.binding())?;
        if Offline.decide(command, p.before)? != Action::SetFixture(p.desired) {
            return Err(Denial::Stale);
        }
        let now = target.observe()?;
        self.check(now)?;
        if now != p.before {
            return Err(Denial::Stale);
        }
        self.validate(p, target.binding())?;
        now.revision.next()
    }

    pub fn confirm(&self, p: Approval, command: &str, target: &impl ActionExecutor) -> Outcome {
        use Outcome::*;
        if self.busy.replace(true) {
            return RejectedBeforeDispatch(Denial::Unavailable);
        }
        // Unwinding after an adapter error must never leave a runnable session.
        struct Guard<'a>(&'a Session);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    self.0.stop()
                }
                self.0.busy.set(false);
            }
        }
        let _guard = Guard(self);
        let expected = match self.recheck(&p, command, target) {
            Ok(rev) => rev,
            Err(e) => return RejectedBeforeDispatch(e),
        };
        let dispatched = Cell::new(false);
        let start = Instant::now();
        let result = target.apply(Grant {
            session: self,
            ticket: &p,
            dispatched: &dispatched,
        });
        let elapsed = start.elapsed();
        if !dispatched.get() {
            return RejectedBeforeDispatch(result.err().unwrap_or(Denial::Verification));
        }
        if result.is_err() {
            self.stop();
            return OutcomeUnknown;
        }
        if let Ok(after) = target.observe()
            && self.check(after).is_ok()
            && target.binding().0.get() == p.identity
            && after.state == p.desired
            && after.revision == expected
            && self.cancel.generation() == Ok(Generation(p.generation.0 + 1))
        {
            return AppliedAndVerified(after.state, elapsed);
        }
        self.stop();
        AppliedButUnverified
    }
}

#[cfg(test)]
mod tests;
