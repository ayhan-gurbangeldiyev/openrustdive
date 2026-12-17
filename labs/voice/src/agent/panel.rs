//! Floating agent panel: start or stop the session, review each proposed
//! action, and see what was heard and done. Escape anywhere stops the session.
use super::{Decision, Session, tr};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer,
};
use std::cell::{OnceCell, RefCell};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

const START: isize = 1;
const APPROVE: isize = 2;
const REJECT: isize = 3;
const AUTO: isize = 4;
const ESCAPE: u16 = 53;
const W: f64 = 400.;
const H: f64 = 300.;
const MARK: f64 = 30.;

/// Set from the event monitors, read on the next timer tick.
static ESCAPE_PRESSED: AtomicBool = AtomicBool::new(false);

fn s(t: &str) -> Retained<NSString> {
    NSString::from_str(t)
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub struct Ui {
    panel: Retained<NSPanel>,
    marker: Retained<NSPanel>,
    status: Retained<NSTextField>,
    action: Retained<NSTextField>,
    log: Retained<NSTextField>,
    start: Retained<NSButton>,
    approve: Retained<NSButton>,
    reject: Retained<NSButton>,
    auto: Retained<NSButton>,
    session: RefCell<Option<Session>>,
    message: RefCell<String>,
    _timer: RefCell<Option<Retained<NSTimer>>>,
    _monitors: RefCell<Vec<Retained<AnyObject>>>,
}

define_class!(
    // SAFETY: NSObject subclass owned by `run` for the lifetime of the event loop.
    // Only AppKit dispatches its selectors, on the main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<Ui>]
    pub struct AgentController;
    unsafe impl NSObjectProtocol for AgentController {}
    unsafe impl NSApplicationDelegate for AgentController {}
    unsafe impl NSWindowDelegate for AgentController {
        #[unsafe(method(windowWillClose:))]
        #[allow(non_snake_case)]
        fn windowWillClose(&self, _: &NSNotification) {
            self.stop();
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
    impl AgentController {
        #[unsafe(method(press:))]
        fn press(&self, b: &NSButton) { self.action(b.tag()); }
        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) { self.refresh(); }
    }
);

impl AgentController {
    fn ui(&self) -> &Ui {
        self.ivars().get().expect("agent UI installed")
    }

    fn action(&self, tag: isize) {
        let ui = self.ui();
        match tag {
            START => {
                if ui.session.borrow().is_some() {
                    self.stop();
                } else {
                    let auto = ui.auto.state() == NSControlStateValueOn;
                    match Session::start(auto) {
                        Ok(session) => {
                            ui.message.replace(String::new());
                            ui.session.replace(Some(session));
                        }
                        Err(msg) => {
                            ui.message.replace(msg.into());
                        }
                    }
                }
            }
            APPROVE | REJECT => {
                if let Some(session) = ui.session.borrow().as_ref() {
                    let id = session
                        .shared
                        .pending
                        .lock()
                        .ok()
                        .and_then(|p| p.as_ref().map(|p| p.call.id.clone()));
                    if let Some(id) = id {
                        session.decide(if tag == APPROVE {
                            Decision::Approve(id)
                        } else {
                            Decision::Reject(id)
                        });
                    }
                }
            }
            AUTO => {
                if let Some(session) = ui.session.borrow().as_ref() {
                    let on = ui.auto.state() == NSControlStateValueOn;
                    session.shared.auto.store(on, Ordering::Release);
                }
            }
            _ => {}
        }
        self.refresh();
    }

    fn stop(&self) {
        let ui = self.ui();
        if let Some(session) = ui.session.borrow_mut().as_mut() {
            session.stop();
            ui.message.replace(tr("Durduruldu.", "Stopped.").into());
        }
    }

    fn refresh(&self) {
        let ui = self.ui();
        if ESCAPE_PRESSED.swap(false, Ordering::AcqRel) {
            let own = ui
                .session
                .borrow()
                .as_ref()
                .is_some_and(|s| s.shared.typing_escape.load(Ordering::Acquire));
            // Only the agent's own synthesized Escape is ignored.
            if !own {
                self.stop();
            }
        }
        let finished = ui
            .session
            .borrow()
            .as_ref()
            .is_some_and(|s| s.task.is_finished());
        if finished && let Some(session) = ui.session.take() {
            let msg = match session.task.join() {
                Ok(Ok(())) => tr(
                    "Oturum durdu. Mikrofon kapalı.",
                    "Session stopped. Microphone off.",
                ),
                Ok(Err(msg)) => msg,
                Err(_) => tr(
                    "Oturum beklenmedik şekilde durdu.",
                    "The session stopped unexpectedly.",
                ),
            };
            ui.message.replace(msg.into());
        }
        let session = ui.session.borrow();
        let (status, pending, marker, log) = match session.as_ref() {
            Some(sess) => {
                let sh = &sess.shared;
                let status = sh.status.lock().map(|s| s.clone()).unwrap_or_default();
                let pending = sh.pending.lock().ok().and_then(|p| {
                    p.as_ref().map(|p| match &p.call.action {
                        Ok(a) => openrustdive_agent::describe(a, crate::language::turkish()),
                        Err(_) => p.call.name.clone(),
                    })
                });
                let marker = sh.marker.lock().ok().and_then(|m| *m);
                let log = sh
                    .log
                    .lock()
                    .map(|l| l.iter().cloned().collect::<Vec<_>>().join("\n"))
                    .unwrap_or_default();
                (status, pending, marker, log)
            }
            None => (ui.message.borrow().clone(), None, None, String::new()),
        };
        let active = session.is_some();
        drop(session);
        ui.status.setStringValue(&s(&if status.is_empty() {
            tr(
                "Başlat'a bas, sonra ne yapmak istediğini söyle. Esc her an durdurur.",
                "Press Start, then say what you want done. Esc stops at any time.",
            )
            .to_owned()
        } else {
            status
        }));
        ui.action
            .setStringValue(&s(pending.as_deref().unwrap_or("")));
        ui.log.setStringValue(&s(&log));
        ui.start.setTitle(&s(if active {
            tr("Durdur (Esc)", "Stop (Esc)")
        } else {
            tr("Başlat", "Start")
        }));
        ui.approve.setEnabled(pending.is_some());
        ui.reject.setEnabled(pending.is_some());
        match marker {
            Some((x, y)) => {
                // Quartz points have a top-left origin; AppKit uses bottom-left of the main screen.
                let height = NSScreen::mainScreen(self.mtm())
                    .map(|s| s.frame().size.height)
                    .unwrap_or(0.);
                ui.marker
                    .setFrameOrigin(NSPoint::new(x - MARK / 2., height - y - MARK / 2.));
                ui.marker.orderFrontRegardless();
            }
            None => ui.marker.orderOut(None),
        }
    }
}

fn label(
    m: MainThreadMarker,
    root: &NSView,
    frame: NSRect,
    size: f64,
    bold: bool,
) -> Retained<NSTextField> {
    let v = NSTextField::wrappingLabelWithString(&s(""), m);
    let font = if bold {
        NSFont::boldSystemFontOfSize(size)
    } else {
        NSFont::systemFontOfSize(size)
    };
    v.setFont(Some(&font));
    v.setFrame(frame);
    root.addSubview(&v);
    v
}

fn button(
    m: MainThreadMarker,
    root: &NSView,
    owner: &AgentController,
    title: &str,
    tag: isize,
    frame: NSRect,
) -> Retained<NSButton> {
    // SAFETY: `press:` takes one NSButton argument; the controller outlives the button.
    let b = unsafe {
        NSButton::buttonWithTitle_target_action(&s(title), Some(owner), Some(sel!(press:)), m)
    };
    b.setTag(tag);
    b.setFrame(frame);
    root.addSubview(&b);
    b
}

fn monitors() -> Vec<Retained<AnyObject>> {
    let global = block2::RcBlock::new(|event: NonNull<NSEvent>| {
        // SAFETY: AppKit passes a valid event for the duration of the handler.
        if unsafe { event.as_ref() }.keyCode() == ESCAPE {
            ESCAPE_PRESSED.store(true, Ordering::Release);
        }
    });
    let local = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: As above. Returning the event keeps normal delivery.
        if unsafe { event.as_ref() }.keyCode() == ESCAPE {
            ESCAPE_PRESSED.store(true, Ordering::Release);
        }
        event.as_ptr()
    });
    let mut out = Vec::new();
    // Global key monitors need the Accessibility permission; without it only the local one fires.
    if let Some(m) =
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &global)
    {
        out.push(m);
    }
    // SAFETY: The handler returns the event it was given.
    if let Some(m) = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &local)
    } {
        out.push(m);
    }
    out
}

/// Run the agent panel as the whole application.
pub fn run(m: MainThreadMarker) {
    let app = NSApplication::sharedApplication(m);
    // An accessory app with a non-activating panel never takes keyboard focus
    // from the app the agent is operating, even when its buttons are clicked.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    // SAFETY: NSObject initializer; owned until the event loop exits.
    let c: Retained<AgentController> = unsafe {
        msg_send![
            super(AgentController::alloc(m).set_ivars(OnceCell::new())),
            init
        ]
    };
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(m),
        rect(0., 0., W, H),
        NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::UtilityWindow
            | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: The controller keeps both panels; disable release-on-close before use.
    unsafe {
        panel.setReleasedWhenClosed(false);
    }
    panel.setTitle(&s("OpenRustDive Agent"));
    panel.setFloatingPanel(true);
    panel.setLevel(NSFloatingWindowLevel);
    panel.setHidesOnDeactivate(false);
    panel.setBecomesKeyOnlyIfNeeded(true);
    let marker = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(m),
        rect(0., 0., MARK, MARK),
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: As above.
    unsafe {
        marker.setReleasedWhenClosed(false);
    }
    marker.setOpaque(false);
    marker.setBackgroundColor(Some(&NSColor::clearColor()));
    marker.setIgnoresMouseEvents(true);
    marker.setLevel(NSStatusWindowLevel);
    marker.setHasShadow(false);
    let dot = NSBox::new(m);
    dot.setBoxType(NSBoxType::Custom);
    dot.setBorderWidth(3.);
    dot.setBorderColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
        0.97, 0.45, 0.095, 1.,
    ));
    dot.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
        0.97, 0.45, 0.095, 0.25,
    ));
    dot.setCornerRadius(MARK / 2.);
    dot.setFrame(rect(0., 0., MARK, MARK));
    if let Some(v) = marker.contentView() {
        v.addSubview(&dot);
    }
    let root = panel.contentView().expect("panel content view");
    let status = label(m, &root, rect(16., H - 62., W - 32., 46.), 13., false);
    let action = label(m, &root, rect(16., H - 110., W - 32., 40.), 15., true);
    let approve = button(
        m,
        &root,
        &c,
        tr("Onayla", "Approve"),
        APPROVE,
        rect(12., H - 150., 130., 32.),
    );
    let reject = button(
        m,
        &root,
        &c,
        tr("Reddet", "Reject"),
        REJECT,
        rect(146., H - 150., 110., 32.),
    );
    let start = button(
        m,
        &root,
        &c,
        tr("Başlat", "Start"),
        START,
        rect(W - 140., H - 150., 128., 32.),
    );
    let log = label(m, &root, rect(16., 44., W - 32., 100.), 11., false);
    log.setTextColor(Some(&NSColor::secondaryLabelColor()));
    let auto = button(
        m,
        &root,
        &c,
        tr(
            "Otomatik onay (hassas eylemler yine sorulur)",
            "Auto-approve (sensitive actions still ask)",
        ),
        AUTO,
        rect(12., 10., W - 24., 24.),
    );
    auto.setButtonType(NSButtonType::Switch);
    auto.setState(NSControlStateValueOff);
    // SAFETY: `tick:` takes one NSTimer argument; the controller outlives the timer.
    let timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            0.12,
            &c,
            sel!(tick:),
            None,
            true,
        )
    };
    let _ = c.ivars().set(Ui {
        panel,
        marker,
        status,
        action,
        log,
        start,
        approve,
        reject,
        auto,
        session: RefCell::default(),
        message: RefCell::default(),
        _timer: RefCell::new(Some(timer)),
        _monitors: RefCell::new(monitors()),
    });
    let ui = c.ui();
    ui.panel.setDelegate(Some(ProtocolObject::from_ref(&*c)));
    app.setDelegate(Some(ProtocolObject::from_ref(&*c)));
    if let Some(screen) = NSScreen::mainScreen(m) {
        let f = screen.visibleFrame();
        ui.panel.setFrameOrigin(NSPoint::new(
            f.origin.x + f.size.width - W - 24.,
            f.origin.y + f.size.height - H - 24.,
        ));
    }
    app.finishLaunching();
    c.refresh();
    ui.panel.orderFrontRegardless();
    app.run();
    drop(c);
}
