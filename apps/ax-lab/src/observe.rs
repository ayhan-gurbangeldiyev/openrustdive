use crate::native::{self, Element, Requirement};
use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Application,
    Signature,
    Terminated,
    Permission,
    Focus,
    Window,
    Element,
    Secure,
    Absent,
    Timeout,
    Unavailable,
    Stale,
    Value,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instance {
    pub pid: i32,
    pub start: (u64, u64),
    pub alive: bool,
}

const LIMIT: Duration = Duration::from_millis(750);
fn gate(
    trusted: bool,
    alive: bool,
    expected: Instance,
    current: Instance,
    elapsed: Duration,
) -> Result<()> {
    if !trusted {
        return Err(Error::Permission);
    }
    if !alive {
        return Err(Error::Terminated);
    }
    if elapsed >= LIMIT {
        return Err(Error::Timeout);
    }
    if expected != current {
        return Err(Error::Stale);
    }
    Ok(())
}
fn same_targets(window: bool, element: bool) -> Result<()> {
    if !window {
        return Err(Error::Window);
    }
    if !element {
        return Err(Error::Element);
    }
    Ok(())
}
fn static_only(is_static: bool, subrole: Result<bool>) -> Result<()> {
    if !is_static {
        return Err(Error::Secure);
    }
    match subrole {
        Err(Error::Absent) => Ok(()),
        Ok(_) => Err(Error::Secure), // No subrole is expected. Reject secure and unknown subroles.
        Err(e) => Err(e),
    }
}
// A window can have anonymous decoration text. Skip it without reading its value.
// The selected element still needs one exact ID and a fresh ID check at use.
fn candidate(previous: bool, id: Result<bool>) -> Result<bool> {
    match id {
        Ok(true) if previous => Err(Error::Element),
        Ok(true) => Ok(true),
        Ok(false) | Err(Error::Absent) => Ok(false),
        Err(e) => Err(e),
    }
}

pub struct Helper {
    child: Child,
    path: PathBuf,
    req: Requirement,
    instance: Instance,
    window: String,
    label: String,
}
impl Drop for Helper {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}
impl Helper {
    // End the owned fixture by closing its lifetime pipe. Do not reap the PID
    // until all checks against the dead instance are finished.
    pub fn close_pipe(&mut self) {
        drop(self.child.stdin.take());
    }
    pub fn start() -> Result<Self> {
        let root = std::env::current_exe().map_err(|_| Error::Application)?;
        let mac = root.parent().ok_or(Error::Application)?;
        let path = mac.join("../Helpers/AXSample.app/Contents/MacOS/ord-ax-helper");
        let path = path.canonicalize().map_err(|_| Error::Application)?;
        if !path.starts_with(mac.parent().ok_or(Error::Application)?.join("Helpers")) {
            return Err(Error::Application);
        }
        let req = Requirement::check_file(&path)?;
        let nonce = native::nonce();
        let child = Command::new(&path)
            .arg(&nonce)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| Error::Application)?;
        let pid = child.id() as i32;
        let mut owner = Self {
            child,
            path,
            req,
            instance: Instance {
                pid,
                start: (0, 0),
                alive: false,
            },
            window: format!("window-{nonce}"),
            label: format!("sample-{nonce}"),
        };
        let stdout = owner.child.stdout.take().ok_or(Error::Unavailable)?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = BufReader::new(stdout).read_line(&mut s);
            let _ = tx.send(s == "initialized\n");
        });
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(true) => (),
            Ok(false) => return Err(Error::Terminated),
            Err(_) => return Err(Error::Timeout),
        }
        owner.instance = native::instance(pid, &owner.path)?;
        if !owner.instance.alive {
            return Err(Error::Terminated);
        }
        owner.req.live(pid)?;
        Ok(owner)
    }
    /// Diagnostic only. No AX application object, metadata or value access.
    pub fn preflight(&self) -> Result<[Duration; 3]> {
        let start = Instant::now();
        let current = native::instance(self.instance.pid, &self.path)?;
        if current != self.instance {
            return Err(Error::Stale);
        }
        let proc = Instant::now();
        self.req.live(current.pid)?;
        let code = Instant::now();
        std::hint::black_box(native::trusted());
        Ok([proc - start, code - proc, code.elapsed()])
    }
    fn revalidate(&self, start: Instant) -> Result<()> {
        let pid = self.instance.pid;
        let current = native::instance(pid, &self.path)?;
        self.req.live(pid)?;
        gate(
            native::trusted(),
            current.alive,
            self.instance,
            current,
            start.elapsed(),
        )
    }
    fn identify(&self, app: &Element) -> Result<(Element, Element)> {
        let pid = self.instance.pid;
        let w = app.focused(pid)?;
        if !w.matches("AXRole", "AXWindow")? || !w.matches("AXIdentifier", &self.window)? {
            return Err(Error::Window);
        }
        let mut sample = None;
        for e in w.children(pid)? {
            if !e.matches("AXRole", "AXStaticText")? {
                continue;
            }
            if candidate(sample.is_some(), e.candidate_id(&self.label))? {
                sample = Some(e);
            }
        }
        Ok((w, sample.ok_or(Error::Element)?))
    }
    fn guard(&self, e: &Element) -> Result<()> {
        let role = e.matches("AXRole", "AXStaticText")?;
        static_only(role, e.matches("AXSubrole", "AXSecureTextField"))?;
        if !e.matches("AXIdentifier", &self.label)? {
            return Err(Error::Element);
        }
        Ok(())
    }
}

pub struct Observation {
    refs: Option<(Instance, Element, Element, Element)>,
    invalid: bool,
}
#[derive(Default, Debug)]
pub struct Sample(pub [Duration; 7]);
impl Observation {
    pub fn fresh() -> Self {
        Self {
            refs: None,
            invalid: false,
        }
    }
    pub fn once(&mut self, h: &Helper) -> Result<Sample> {
        if self.invalid {
            return Err(Error::Stale);
        }
        let result = self.observe(h);
        if result.is_err() {
            self.invalid = true;
            self.refs = None
        }
        result
    }
    fn observe(&mut self, h: &Helper) -> Result<Sample> {
        let start = Instant::now();
        if !native::trusted() {
            return Err(Error::Permission);
        }
        let t1 = Instant::now();
        let pid = h.instance.pid;
        let current = native::instance(pid, &h.path)?;
        gate(true, current.alive, h.instance, current, start.elapsed())?;
        let t2 = Instant::now();
        h.req.live(pid)?;
        let t3 = Instant::now();
        let previous = self.refs.take();
        let (app, old) = match previous {
            Some((instance, a, w, e)) if instance == current => (a, Some((w, e))),
            Some(_) => return Err(Error::Stale),
            None => (Element::app(pid)?, None),
        };
        let t4 = Instant::now();
        let (window, label) = h.identify(&app)?;
        if let Some((w, e)) = &old {
            same_targets(w.same(&window), e.same(&label))?
        }
        let t5 = Instant::now();
        h.revalidate(start)?;
        if !app.focused(pid)?.same(&window) {
            return Err(Error::Focus);
        }
        h.guard(&label)?;
        if !native::trusted() {
            return Err(Error::Permission);
        }
        if start.elapsed() >= LIMIT {
            return Err(Error::Timeout);
        }
        let t6 = Instant::now();
        // The only value operation. Never return, print or persist the raw CF value.
        if !label.matches("AXValue", "Ready")? {
            return Err(Error::Value);
        }
        let t7 = Instant::now();
        let (w, e) = h.identify(&app)?;
        same_targets(window.same(&w), label.same(&e))?;
        h.guard(&e)?;
        h.revalidate(start)?;
        let end = Instant::now();
        self.refs = Some((current, app, window, label));
        Ok(Sample([
            t2 - t1,
            t4 - t3,
            t5 - t4,
            t7 - t6,
            (t3 - t2) + (t6 - t5) + (end - t7),
            t1 - start,
            end - start,
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anonymous_decoration_is_never_a_target() {
        for found in [true, false] {
            assert!(!candidate(found, Err(Error::Absent)).unwrap());
            assert!(!candidate(found, Ok(false)).unwrap());
        }
        assert!(candidate(false, Ok(true)).unwrap());
        assert_eq!(candidate(true, Ok(true)), Err(Error::Element));
    }
    #[test]
    fn discovery_errors_are_fatal() {
        for e in [
            Error::Permission,
            Error::Timeout,
            Error::Terminated,
            Error::Element,
        ] {
            assert_eq!(candidate(false, Err(e)), Err(e));
            assert_eq!(candidate(true, Err(e)), Err(e));
        }
    }
    const A: Instance = Instance {
        pid: 123,
        alive: true,
        start: (12, 34),
    };
    #[test]
    fn process_restart() {
        assert_eq!(
            gate(true, true, A, Instance { pid: 124, ..A }, Duration::ZERO),
            Err(Error::Stale)
        );
    }
    #[test]
    fn pid_reuse() {
        assert_eq!(
            gate(
                true,
                true,
                A,
                Instance {
                    start: (12, 35),
                    ..A
                },
                Duration::ZERO
            ),
            Err(Error::Stale)
        );
    }
    #[test]
    fn helper_termination() {
        assert_eq!(
            gate(true, false, A, A, Duration::ZERO),
            Err(Error::Terminated)
        );
    }
    #[test]
    fn stale_element() {
        assert_eq!(same_targets(true, false), Err(Error::Element));
    }
    #[test]
    fn replaced_window() {
        assert_eq!(same_targets(false, true), Err(Error::Window));
    }
    #[test]
    fn permission_revoked() {
        assert!(gate(true, true, A, A, Duration::ZERO).is_ok());
        assert_eq!(
            gate(false, true, A, A, Duration::ZERO),
            Err(Error::Permission)
        );
    }
    #[test]
    fn secure_and_unknown_fields_rejected_before_read() {
        use std::cell::Cell;
        let reads = Cell::new(0);
        let attempt = |role, subrole| {
            static_only(role, subrole)?;
            reads.set(reads.get() + 1);
            Ok::<(), Error>(())
        };
        assert_eq!(attempt(false, Ok(true)), Err(Error::Secure));
        assert_eq!(attempt(true, Ok(true)), Err(Error::Secure));
        assert_eq!(attempt(true, Ok(false)), Err(Error::Secure));
        assert_eq!(attempt(false, Err(Error::Absent)), Err(Error::Secure));
        assert_eq!(attempt(true, Err(Error::Timeout)), Err(Error::Timeout));
        assert_eq!(reads.get(), 0);
        attempt(true, Err(Error::Absent)).unwrap();
        assert_eq!(reads.get(), 1);
    }
    #[test]
    fn deadline_inclusive() {
        assert_eq!(gate(true, true, A, A, LIMIT), Err(Error::Timeout));
        assert!(gate(true, true, A, A, LIMIT - Duration::from_nanos(1)).is_ok());
    }
}
