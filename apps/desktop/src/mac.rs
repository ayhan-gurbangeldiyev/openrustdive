//! AppKit main-thread adapter. No system-wide AX tree, synthetic input or screen reads.
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor, NSControlTextEditingDelegate, NSFont,
    NSImageView, NSMenu, NSMenuItem, NSTextField, NSTextFieldDelegate, NSWindow, NSWindowDelegate,
    NSWindowStyleMask,
};
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use openrustdive_core::{
    Accessibility, ActionExecutor, Denial, FIXTURE_ID, Grant, Observation, Session, Task,
    registry::{Capability, Provider, Route},
};
use std::cell::{Cell, OnceCell, RefCell};
use std::time::{Duration, Instant};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
}

fn string(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

struct Fixture {
    window: Retained<NSWindow>,
    field: Retained<NSTextField>,
    revision: u64,
}

impl Accessibility for Fixture {
    fn observe(&self) -> Result<Observation, Denial> {
        // Check identity and role before asking for any value.
        let id = self
            .field
            .accessibilityIdentifier()
            .ok_or(Denial::WrongTarget)?;
        let cell = self.field.cell().ok_or(Denial::WrongTarget)?;
        let role = cell.accessibilityRole().ok_or(Denial::Sensitive)?;
        if !self.window.isKeyWindow()
            || self.field.window().as_deref() != Some(&*self.window)
            || id.to_string() != FIXTURE_ID
            || role.to_string() != "AXStaticText"
            || self.field.isEditable()
        {
            return Err(Denial::WrongTarget);
        }
        let value = cell
            .accessibilityValue()
            .ok_or(Denial::Unavailable)?
            .downcast::<NSString>()
            .map_err(|_| Denial::Sensitive)?;
        let state = match value.to_string().as_str() {
            "Open" => Task::Open,
            "Complete" => Task::Complete,
            _ => return Err(Denial::Sensitive),
        };
        Ok(Observation {
            state,
            revision: self.revision,
            owned: true,
            sensitive: false,
        })
    }
}

impl ActionExecutor for Fixture {
    fn apply(&mut self, grant: Grant) -> Result<(), Denial> {
        let next = self.revision.checked_add(1).ok_or(Denial::Verification)?;
        self.field
            .setStringValue(&string(grant.into_task().label()));
        self.revision = next;
        Ok(())
    }
}

struct Panel {
    fixture: RefCell<Fixture>,
    session: RefCell<Session>,
    command: Retained<NSTextField>,
    status: Retained<NSTextField>,
    timing: Retained<NSTextField>,
    preview: Retained<NSButton>,
    apply: Retained<NSButton>,
    stop: Retained<NSButton>,
    reset: Retained<NSButton>,
}

impl Panel {
    fn build(owner: &Controller) -> Self {
        let mtm = owner.mtm();
        // SAFETY: The panel retains the window and disables AppKit's extra release on close.
        let window = unsafe {
            let w = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0., 0., 640., 496.),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable,
                NSBackingStoreType::Buffered,
                false,
            );
            w.setReleasedWhenClosed(false);
            w
        };
        window.setTitle(&string("OpenRustDive  ·  Developer Preview"));
        window.center();
        let view = window.contentView().expect("AppKit content view");
        let label = |text: &str, x, y, w, size, bold| {
            let field = NSTextField::labelWithString(&string(text), mtm);
            field.setFrame(rect(x, y, w, size + 9.));
            let font = if bold {
                NSFont::boldSystemFontOfSize(size)
            } else {
                NSFont::systemFontOfSize(size)
            };
            field.setFont(Some(&font));
            view.addSubview(&field);
            field
        };
        let button = |title: &str, action: Sel, x, y, w| {
            // SAFETY: All selectors below are registered on Controller with one object argument.
            // The controller is retained through the application event loop.
            let b = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &string(title),
                    Some(owner),
                    Some(action),
                    mtm,
                )
            };
            b.setFrame(rect(x, y, w, 36.));
            view.addSubview(&b);
            b
        };
        if let Some(icon) = NSApplication::sharedApplication(mtm).applicationIconImage() {
            let image = NSImageView::imageViewWithImage(&icon, mtm);
            image.setFrame(rect(26., 403., 72., 72.));
            view.addSubview(&image);
        }
        for y in [241., 119.] {
            let line = NSBox::new(mtm);
            line.setBoxType(NSBoxType::Separator);
            line.setFrame(rect(32., y, 576., 1.));
            view.addSubview(&line);
        }
        let tag = label(
            "OPENRUSTDIVE     /     OFFLINE",
            108.,
            444.,
            350.,
            12.,
            true,
        );
        tag.setTextColor(Some(&NSColor::systemOrangeColor()));
        label("Try a safe local action", 107., 406., 360., 25., true);
        label(
            "Only the sample task below can change. No model, account or network required.",
            30.,
            372.,
            584.,
            14.,
            false,
        );
        label("Command", 30., 330., 200., 14., true);
        let command = NSTextField::textFieldWithString(&string("complete task"), mtm);
        // SAFETY: The delegate outlives the field and Return only triggers a dry run.
        unsafe {
            command.setDelegate(Some(ProtocolObject::from_ref(owner)));
            command.setTarget(Some(owner));
            command.setAction(Some(sel!(preview:)));
        }
        command.setAccessibilityLabel(Some(&string("Command")));
        command.setFrame(rect(32., 291., 434., 32.));
        command.setFont(Some(&NSFont::systemFontOfSize(17.)));
        view.addSubview(&command);
        let preview = button("Preview", sel!(preview:), 476., 289., 135.);
        preview.setKeyEquivalent(&string("\r"));
        label(
            "Use “complete task” or “reopen task”. Return previews without changing the task.",
            30.,
            260.,
            590.,
            13.,
            false,
        );
        label("Sample task", 30., 205., 144., 16., true);
        let field = label("Open", 178., 201., 190., 22., true);

        field.setAccessibilityIdentifier(Some(&string(FIXTURE_ID)));
        field.setAccessibilityLabel(Some(&string("Sample task status")));
        let apply = button("Apply once", sel!(applyOnce:), 476., 198., 135.);
        apply.setEnabled(false);
        let status = label(
            "Dry run by default. Preview a command to begin.",
            30.,
            159.,
            583.,
            15.,
            true,
        );
        let timing = label(
            "Stop discards the preview. Use Reset to start a new session.",
            30.,
            132.,
            580.,
            13.,
            false,
        );
        let stop = button("Stop  ⌘.", sel!(halt:), 472., 435., 139.);
        stop.setKeyEquivalent(&string("."));
        stop.setKeyEquivalentModifierMask(objc2_app_kit::NSEventModifierFlags::Command);
        stop.setHasDestructiveAction(true);
        let reset = button("Reset session", sel!(reset:), 472., 74., 139.);
        label(
            "Permissions  ·  No grants needed",
            30.,
            87.,
            425.,
            14.,
            true,
        );
        // SAFETY: Read-only system preflights, no prompt and no content capture.
        let (ax, screen) = unsafe { (AXIsProcessTrusted() != 0, CGPreflightScreenCaptureAccess()) };
        let flag = |b| if b { "granted" } else { "not granted" };
        label(
            &format!("Accessibility: {}     Screen: {}", flag(ax), flag(screen)),
            30.,
            60.,
            570.,
            13.,
            false,
        );
        label(
            "Microphone off  ·  Screen capture off  ·  Leave system permissions unchanged.",
            30.,
            26.,
            590.,
            13.,
            false,
        );
        window.setInitialFirstResponder(Some(&command));
        window.setDelegate(Some(ProtocolObject::from_ref(owner)));
        Self {
            fixture: RefCell::new(Fixture {
                window,
                field,
                revision: 0,
            }),
            session: RefCell::new(Session::default()),
            command,
            status,
            timing,
            preview,
            apply,
            stop,
            reset,
        }
    }

    fn invalidate(&self) {
        self.session.borrow_mut().cancel();
        if self.apply.isEnabled() {
            self.apply.setEnabled(false);
            self.status
                .setStringValue(&string("Preview cleared  ·  No change made."));
            self.timing
                .setStringValue(&string("Preview again before applying the task change."));
        }
    }
    fn review(&self) {
        self.apply.setEnabled(false);
        let Ok(Route::Fixture(planner)) = Provider::Offline.route(Capability::Planning, false)
        else {
            return;
        };
        let command = self.command.stringValue().to_string();
        let result = self
            .session
            .borrow_mut()
            .preview(&command, &*self.fixture.borrow(), &planner);
        match result {
            Ok((task, trace)) => {
                self.status.setStringValue(&string(&format!(
                    "Dry run  ·  Set sample task to “{}”?",
                    task.label()
                )));
                self.timing.setStringValue(&string(&format!(
                    "AX read + decision: {:.3} ms  ·  Approval expires in 15 seconds.",
                    ms(trace.total)
                )));
                self.apply.setEnabled(true);
            }
            Err(Denial::Stopped) => self.halt(),
            Err(err) => self.denied(err),
        }
    }

    fn commit(&self) {
        self.apply.setEnabled(false);
        let cmd = self.command.stringValue().to_string();
        let mut session = self.session.borrow_mut();
        let result = session.confirm(&cmd, &mut *self.fixture.borrow_mut());
        match result {
            Ok((task, elapsed)) => {
                self.status.setStringValue(&string(&format!(
                    "Verified  ·  Sample task is “{}”.",
                    task.label()
                )));
                self.timing.setStringValue(&string(&format!(
                    "Dispatch: {:.3} ms  ·  No changes outside this window.",
                    ms(elapsed)
                )));
                self.command.setStringValue(&string(if task == Task::Open {
                    "complete task"
                } else {
                    "reopen task"
                }));
            }
            Err(err) => self.denied(err),
        }
    }
    fn denied(&self, err: Denial) {
        self.status
            .setStringValue(&string(&format!("Blocked  ·  {err:?}")));
        self.timing.setStringValue(&string(
            "Check the sample task and preview a supported command again.",
        ));
    }
    fn halt(&self) {
        let start = Instant::now();
        self.session.borrow_mut().stop();
        self.apply.setEnabled(false);
        self.preview.setEnabled(false);
        self.command.setEnabled(false);
        self.status
            .setStringValue(&string("Stopped  ·  Pending approval discarded."));
        self.timing.setStringValue(&string(&format!(
            "Stop handled in {:.3} ms. Reset to resume.",
            ms(start.elapsed())
        )));
    }
    fn reset(&self) {
        *self.session.borrow_mut() = Session::default();
        self.apply.setEnabled(false);
        self.preview.setEnabled(true);
        self.command.setEnabled(true);
        self.status
            .setStringValue(&string("New session  ·  Dry run by default."));
        self.timing
            .setStringValue(&string("Reset keeps the sample task unchanged."));
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.
}

#[derive(Default)]
struct State {
    panel: OnceCell<Panel>,
    checks: Cell<u8>,
}

define_class!(
    // SAFETY: NSObject has no extra subclass invariants. AppKit calls stay on the main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    struct Controller;
    unsafe impl NSObjectProtocol for Controller {}
    unsafe impl NSApplicationDelegate for Controller {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quit_on_close(&self,_:&NSApplication)->bool{true}
    }
    unsafe impl NSControlTextEditingDelegate for Controller {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self,_:&NSNotification){ self.panel().invalidate(); }
    }
    unsafe impl NSTextFieldDelegate for Controller {}
    unsafe impl NSWindowDelegate for Controller {
        #[unsafe(method(windowDidResignKey:))]
        fn lost_focus(&self,_:&NSNotification) {
            if let Some(p)=self.ivars().panel.get() {
                p.invalidate();
            }
        }
    }
    impl Controller {
        #[unsafe(method(runChecks:))]
        fn run_checks(&self,_:Option<&AnyObject>){
            let p=self.panel();
            if !p.fixture.borrow().window.isKeyWindow() {
                let attempts=self.ivars().checks.get();
                if attempts >= 25 {eprintln!("Fixture needs foreground focus. No action dispatched.");std::process::exit(2)}
                self.ivars().checks.set(attempts+1);
                use objc2_foundation::NSObjectNSDelayedPerforming;
                // SAFETY: retry only this test callback, without acquiring focus or sending input.
                unsafe{self.performSelector_withObject_afterDelay(sel!(runChecks:),None,0.1);}
                return;
            }
            let ok=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
                if std::env::args().nth(1).as_deref()==Some("--bench"){bench(p)}else{smoke(p)}
            })).is_ok();
            std::process::exit(if ok{0}else{1});
        }
        #[unsafe(method(preview:))]
        fn preview(&self,_:&AnyObject){
            use objc2_foundation::NSObjectNSDelayedPerforming;
            self.panel().review();
            // SAFETY: expire: accepts nil and only clears a pending approval.
            unsafe {
                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(self,sel!(expire:),None);
                if self.panel().apply.isEnabled(){
                    self.performSelector_withObject_afterDelay(sel!(expire:),None,15.0);
                }
            }
        }
        #[unsafe(method(expire:))]
        fn expire(&self,_:Option<&AnyObject>){self.panel().invalidate();}
        #[unsafe(method(applyOnce:))]
        fn apply_once(&self,_:&AnyObject){self.panel().commit();}
        #[unsafe(method(halt:))]
        fn halt(&self,_:&AnyObject){self.panel().halt();}
        #[unsafe(method(reset:))]
        fn reset(&self,_:&AnyObject){self.panel().reset();}
    }
);
impl Controller {
    fn panel(&self) -> &Panel {
        self.ivars().panel.get().expect("panel installed")
    }
}

pub fn launch() {
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    let app = NSApplication::sharedApplication(mtm);
    let allocated = Controller::alloc(mtm).set_ivars(State::default());
    // SAFETY: Controller inherits NSObject's designated initializer.
    let controller: Retained<Controller> = unsafe { msg_send![super(allocated), init] };
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    let menu = NSMenu::new(mtm);
    let root = NSMenuItem::new(mtm);
    menu.addItem(&root);
    let items = NSMenu::new(mtm);
    // SAFETY: terminate: is the standard single-argument action on NSApplication.
    unsafe {
        items.addItemWithTitle_action_keyEquivalent(
            &string("Quit OpenRustDive"),
            Some(sel!(terminate:)),
            &string("q"),
        );
    }
    root.setSubmenu(Some(&items));
    app.setMainMenu(Some(&menu));
    let p = controller
        .ivars()
        .panel
        .get_or_init(|| Panel::build(&controller));
    let window = p.fixture.borrow().window.clone();
    app.finishLaunching();
    window.makeKeyAndOrderFront(None);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    let mode = std::env::args().nth(1);
    if matches!(mode.as_deref(), Some("--smoke-test" | "--bench")) {
        use objc2_foundation::NSObjectNSDelayedPerforming;
        // SAFETY: runChecks: takes a nullable object and runs on the main thread.
        unsafe {
            controller.performSelector_withObject_afterDelay(sel!(runChecks:), None, 0.65);
        }
    }
    app.run();
}
fn smoke(p: &Panel) {
    let click = |b: &NSButton| {
        // SAFETY: Invoke only retained buttons owned by the developer fixture.
        unsafe { b.performClick(None) };
    };
    let state = || p.fixture.borrow().observe().expect("static AX label").state;
    assert_eq!(state(), Task::Open);
    click(&p.preview);
    assert!(p.apply.isEnabled());
    assert_eq!(state(), Task::Open);
    click(&p.stop);
    assert!(p.session.borrow().is_stopped() && !p.apply.isEnabled());
    assert_eq!(state(), Task::Open);
    click(&p.reset);
    click(&p.preview);
    click(&p.apply);
    assert_eq!(state(), Task::Complete);
    assert!(!p.apply.isEnabled());
    click(&p.preview);
    click(&p.apply);
    assert_eq!(state(), Task::Open);
    p.command.setStringValue(&string("delete"));
    click(&p.preview);
    assert!(!p.apply.isEnabled());
    println!(
        "PASS AppKit AXStaticText | dry run | stop | reset | confirmed completion | reopen | reject"
    );
}

fn bench(p: &Panel) {
    const N: usize = 1000;
    let mut samples = Vec::with_capacity(N);
    let mut f = p.fixture.borrow_mut();
    let mut session = Session::default();
    let Ok(Route::Fixture(planner)) = Provider::Offline.route(Capability::Planning, false) else {
        unreachable!()
    };
    for i in 0..N {
        let cmd = if i % 2 == 0 {
            "complete task"
        } else {
            "reopen task"
        };
        let start = Instant::now();
        let (requested, t) = session.preview(cmd, &*f, &planner).unwrap();
        let validated = start.elapsed();
        let (actual, dispatch) = session.confirm(cmd, &mut *f).unwrap();
        let verified = start.elapsed();
        assert_eq!(actual, requested);
        let feedback = Instant::now();
        p.status.setStringValue(&string(actual.label()));
        let ui = feedback.elapsed();
        let total = start.elapsed();
        let next = if i % 2 == 0 {
            "reopen task"
        } else {
            "complete task"
        };
        session.preview(next, &*f, &planner).unwrap();
        let stop = Instant::now();
        session.stop();
        assert!(matches!(
            session.confirm(next, &mut *f),
            Err(Denial::Stopped)
        ));
        let cancelled = stop.elapsed();
        session = Session::default();
        samples.push([
            t.observation,
            t.planning,
            t.validation,
            validated,
            dispatch,
            verified,
            ui,
            total,
            cancelled,
        ]);
    }
    println!("metric,n,p50_us,p95_us");
    for (index, name) in [
        "ax_read_and_gate",
        "offline_plan",
        "validation",
        "to_preview",
        "dispatch",
        "to_verified",
        "status_set",
        "end_to_end",
        "cancel_and_reject",
    ]
    .iter()
    .enumerate()
    {
        samples.sort_unstable_by_key(|v| v[index]);
        println!(
            "{name},{N},{:.3},{:.3}",
            ms(samples[N / 2 - 1][index]) * 1000.,
            ms(samples[N * 95 / 100 - 1][index]) * 1000.
        );
    }
    eprintln!("Verified {N}/{N} fixture transitions. Synthetic approvals, offline, no network.");
}
