//! AppKit preview with optional Gemini voice. Intentionally separate from both desktop and core.
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::*;
use objc2_foundation::{
    NSData, NSDictionary, NSNotification, NSObject, NSObjectNSDelayedPerforming, NSObjectProtocol,
    NSPoint, NSRect, NSSize, NSString, NSTimer,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::time::Instant;
mod agent;
mod amber;
mod audio;
mod connections;
mod game;
mod language;
mod live_ui;
mod meter;
mod model;
mod motion;
mod pages;
mod vault;
mod verify;
mod views;
mod voice;
mod voice_ui;
use model::{Demo, Event, Phase::*, SCENES};
use views::*;

const STOP: isize = 10;
const PLAY: isize = 11;
const REOPEN: isize = 12;
const QUESTION: isize = 13;
const RESUME: isize = 14;
const PREVIEW: isize = 15;
const TOGGLE: isize = 16;
const RETRY: isize = 17;
const TRANSPORT: isize = 18;
const WELCOME: isize = 20;
const PROVIDERS: isize = 21;
const PRIVACY: isize = 22;
const START: isize = 23;
const SETTINGS: isize = 30;
const POSITION: isize = 40;
const THEME: isize = 50;
const ACCOUNTS: isize = 35;
const USAGE: isize = 36;
const ISSUE: isize = 37;
const SERVICE: isize = 60;
const COPY_ISSUE: isize = 70;
const CLEAR_ISSUE: isize = 71;
const SHOW_PANEL: isize = 72;

struct Ui {
    vault: vault::Vault,
    voice: voice_ui::VoiceUi,
    usage: meter::Ledger,
    test_mode: bool,
    panel: Retained<NSPanel>,
    status: OnceCell<Retained<NSStatusItem>>,
    window: Retained<NSWindow>,
    logo: Retained<NSImage>,
    demo: Cell<Demo>,
    idle: [RefCell<Option<Retained<NSView>>>; 2],
    last_frame: Cell<Option<NSRect>>,
    anchor: Cell<(bool, bool)>,
    centered: Cell<bool>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    compact: RefCell<Option<std::rc::Rc<motion::Capsule>>>,
    started: Cell<Instant>,

    ticks: Cell<usize>,
    page: Cell<isize>,
    theme: Cell<isize>,
    legacy: bool,
    solid: bool,
    export: bool,
    still: bool,
}
define_class!(
    // SAFETY: NSObject subclass. The main function owns this target and both
    // windows throughout app.run(). Only AppKit dispatches its selectors.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<Ui>]
    struct Controller;
    unsafe impl NSObjectProtocol for Controller {}
    unsafe impl NSApplicationDelegate for Controller {}
    unsafe impl NSWindowDelegate for Controller {
        #[unsafe(method(windowWillClose:))]
        #[allow(non_snake_case)]
        fn windowWillClose(&self,_:&NSNotification){self.stop_voice();self.clear_key();}
    }
    impl Controller {
        #[unsafe(method(voiceTick:))]
 fn voice_tick(&self,_:Option<&AnyObject>){self.refresh_voice();}
 #[unsafe(method(pollKey:))]
        fn poll_key_status(&self,_:Option<&AnyObject>){self.poll_key();}
        #[unsafe(method(press:))]
        fn press(&self,b:&NSButton){self.action(b.tag());}
        #[unsafe(method(choose:))]
        fn choose(&self,item:&NSMenuItem){self.action(item.tag());}
        #[unsafe(method(tick:))]
        fn tick(&self,timer:&NSTimer){
            let ui=self.ui();
            let current=ui.timer.borrow().as_deref().is_some_and(|t|std::ptr::eq(t,timer));
            if current {
                ui.ticks.set(ui.ticks.get()+1);
                self.sample(ui.started.get().elapsed().as_secs_f64());
            }
        }
        #[unsafe(method(advance:))]
        fn advance(&self,_:Option<&AnyObject>){self.transition(Event::Advance);}
        #[unsafe(method(optionsChanged:))]
        fn options_changed(&self,_:&NSNotification){self.clear_cache();self.render(None);}
        #[unsafe(method(checkPlayback:))]
        fn check_playback(&self,_:Option<&AnyObject>){
            let ui=self.ui();
            println!("phase={} animation_callbacks={} timer_active={}",ui.demo.get().phase.title(),ui.ticks.get(),ui.timer.borrow().is_some());
            let menu=ui.status.get().is_some_and(|i| i.isVisible() && i.button(self.mtm()).is_some() && i.menu(self.mtm()).is_some());
            println!("status_menu={menu}");
            let ok=menu && ui.demo.get().phase==Idle && ui.timer.borrow().is_none()
                && self.check_status_routes();
            println!("menu_routes={ok}");
            self.action(STOP);
            std::process::exit(if ok{0}else{1});
        }
        #[unsafe(method(verify:))]
        fn verify(&self,_:Option<&AnyObject>){
            let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||self.verify_views()));
            std::process::exit(if result.is_ok(){0}else{1});
        }
    }
);

impl Controller {
    fn ui(&self) -> &Ui {
        self.ivars().get().expect("installed UI")
    }
    fn action(&self, tag: isize) {
        let u = self.ui();
        if self.voice_active() {
            self.stop_voice();
            return;
        }
        match tag {
            language::SYSTEM..=language::TURKISH
                if u.page.get() == vault::GEMINI && !u.test_mode =>
            {
                self.clear_key();
                language::choose(tag);
                self.show_page(vault::GEMINI);
                return;
            }
            voice_ui::PAGE => {
                u.voice.play.set(false);
                self.clear_key();
                self.transition(Event::Stop);
                u.panel.orderOut(None);
                self.show_page(tag);
                return;
            }
            voice_ui::BEGIN => {
                self.begin_voice(if u.voice.play.get() {
                    voice::Mode::Game
                } else {
                    voice::Mode::Talk
                });
                return;
            }
            voice_ui::GAME if u.page.get() == voice_ui::PAGE => {
                u.voice.play.set(!u.voice.play.get());
                self.show_page(voice_ui::PAGE);
                return;
            }
            voice_ui::CHECK_LIVE => {
                self.begin_voice(voice::Mode::Check);
                return;
            }
            voice_ui::AGENT => {
                self.clear_key();
                self.open_agent();
                return;
            }
            voice_ui::END => return,
            _ => (),
        }
        let event = match tag {
            1..=9 => Event::Scene(SCENES[tag as usize - 1]),
            TRANSPORT => match u.demo.get().phase {
                Idle => Event::Question,
                Error => Event::Play(u.demo.get().reopen),
                Paused => Event::Resume,
                phase if phase.timed().is_some() => Event::Pause,
                _ => return,
            },
            STOP => Event::Stop,
            PLAY => Event::Play(false),
            REOPEN => Event::Play(true),
            QUESTION => Event::Question,
            RESUME => Event::Resume,
            PREVIEW => Event::Preview,
            TOGGLE => Event::Toggle,
            RETRY => Event::Play(u.demo.get().reopen),
            START => {
                u.window.orderOut(None);
                self.transition(Event::Stop);
                Event::Question
            }
            SHOW_PANEL => {
                if u.panel.isVisible() {
                    if u.demo.get().phase == Approval {
                        return;
                    }
                    self.transition(Event::Stop);
                    u.panel.orderOut(None);
                } else {
                    u.panel.orderFrontRegardless();
                }
                return;
            }
            vault::SAVE..=vault::CONFIRM | vault::CANCEL => {
                self.key_action(tag);
                return;
            }
            live_ui::USAGE_LINK | live_ui::KEYS_LINK | live_ui::SECURITY_LINK => {
                if !u.test_mode {
                    live_ui::open_in_browser(tag);
                }
                return;
            }
            live_ui::CALC => {
                if u.page.get() == live_ui::ESTIMATE
                    && let Some(v) = u.window.contentView()
                {
                    live_ui::calculate(&v);
                }
                return;
            }
            COPY_ISSUE | CLEAR_ISSUE | live_ui::GITHUB => {
                if u.page.get() == ISSUE
                    && let Some(root) = u.window.contentView()
                {
                    if tag == CLEAR_ISSUE {
                        self.show_page(ISSUE)
                    } else {
                        if !u.test_mode {
                            connections::copy_issue(
                                &root,
                                &NSPasteboard::generalPasteboard(),
                                tag == live_ui::GITHUB,
                            );
                        }
                    }
                }
                return;
            }
            20..=22 | 30..=38 | 60..=65 => {
                self.show_page(tag);
                return;
            }
            40..=44 => {
                self.render(Some(tag - POSITION));
                return;
            }
            50..=52 => {
                self.appearance(tag - THEME);
                self.render(None);
                if u.window.isVisible() {
                    self.show_page(u.page.get())
                }
                return;
            }
            _ => return,
        };
        if !u.panel.isVisible() && u.status.get().is_some() && tag != STOP {
            u.panel.orderFrontRegardless();
        }
        self.transition(event);
    }
    fn clear_cache(&self) {
        for view in &self.ui().idle {
            view.take();
        }
    }
    fn appearance(&self, index: isize) {
        self.clear_cache();
        let u = self.ui();
        u.theme.set(index);
        // SAFETY: Both exported AppKit appearance constants exist on macOS 14+.
        let theme = unsafe {
            match index {
                1 => NSAppearance::appearanceNamed(NSAppearanceNameAqua),
                2 => NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua),
                _ => None,
            }
        };
        u.panel.setAppearance(theme.as_deref());
        u.window.setAppearance(theme.as_deref());
    }
    fn transition(&self, event: Event) {
        let u = self.ui();
        let mut d = u.demo.get();
        let prior = d.phase;
        d.apply(event);
        u.demo.set(d);
        if prior != d.phase || matches!(event, Event::Scene(_) | Event::Stop) {
            // SAFETY: Cancel only this object's scheduled one-argument advance:.
            unsafe {
                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                    self,
                    sel!(advance:),
                    None,
                )
            }
            u.started.set(Instant::now());
            if let Some((duration, _)) = d.timed() {
                // SAFETY: advance: takes nil and changes only synthetic state.
                unsafe {
                    self.performSelector_withObject_afterDelay(sel!(advance:), None, duration)
                }
            }
        }
        self.render(None);
    }
    fn sample(&self, seconds: f64) {
        let u = self.ui();
        let compact = u.compact.borrow().clone();
        if !compact.is_some_and(|c| c.sample(seconds, true))
            && let Some(timer) = u.timer.take()
        {
            timer.invalidate();
        }
    }
    fn render(&self, position: Option<isize>) {
        let u = self.ui();
        if let Some(timer) = u.timer.take() {
            timer.invalidate()
        }
        let workspace = NSWorkspace::sharedWorkspace();
        let opaque =
            u.solid || u.export || workspace.accessibilityDisplayShouldReduceTransparency();
        let motion = !u.still && !workspace.accessibilityDisplayShouldReduceMotion();
        let d = u.demo.get();
        let panel = &u.panel;
        let screen = panel
            .screen()
            .or_else(|| NSScreen::mainScreen(self.mtm()))
            .expect("display")
            .visibleFrame();
        let (w, h) = dimensions(d);
        let old = panel.frame();
        let right = screen.origin.x + screen.size.width - w;
        let top = screen.origin.y + screen.size.height - h;
        let left = screen.origin.x;
        let bottom = screen.origin.y;
        // Preserve the same corner through a whole expansion, including
        // bottom placements. Only a drag or explicit preset changes it.
        let (x, y) = if position == Some(4) {
            u.centered.set(true);
            (left + (screen.size.width - w) / 2., top - 8.)
        } else if let Some(i) = position {
            u.centered.set(false);
            u.anchor.set((i % 2 != 0, i >= 2));
            (
                if i % 2 == 0 { right - 24. } else { left + 24. },
                if i < 2 {
                    bottom + (screen.size.height - h) * 0.5
                } else {
                    bottom + 24.
                },
            )
        } else if u.centered.get() && u.last_frame.get() == Some(old) {
            (left + (screen.size.width - w) / 2., top - 8.)
        } else {
            u.centered.set(false);
            if u.last_frame.get() != Some(old) {
                u.anchor.set((
                    old.origin.x + old.size.width / 2. < left + screen.size.width / 2.,
                    old.origin.y + old.size.height < bottom + 242.,
                ));
            }
            let (near_left, near_bottom) = u.anchor.get();
            (
                if near_left {
                    old.origin.x
                } else {
                    old.origin.x + old.size.width - w
                },
                if near_bottom {
                    old.origin.y
                } else {
                    old.origin.y + old.size.height - h
                },
            )
        };
        let frame = rect(x.max(left).min(right), y.max(bottom).min(top), w, h);
        // Only the two stateless Idle layouts are retained between transitions.
        let content = if d.phase == Idle {
            u.compact.take();
            let slot = &u.idle[usize::from(d.expanded)];
            let cached = slot.borrow().clone();
            cached.unwrap_or_else(|| {
                let v = self.panel_view(d, opaque);
                slot.replace(Some(v.clone()));
                v
            })
        } else {
            self.panel_view(d, opaque)
        };
        panel.setContentView(None);
        panel.setFrame_display(frame, false);
        panel.setContentView(Some(&content));
        u.last_frame.set(Some(panel.frame()));
        panel.invalidateShadow();
        let compact = u.compact.borrow().clone();
        let animated = motion && d.timed().is_some();
        if compact.is_some_and(|c| c.sample(u.started.get().elapsed().as_secs_f64(), animated)) {
            // SAFETY: tick: accepts an NSTimer. Invalidated on each rebuild, including Stop.
            let timer = unsafe {
                NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                    1. / 60.,
                    self,
                    sel!(tick:),
                    None,
                    true,
                )
            };
            u.timer.replace(Some(timer));
        }
    }
    fn menu(&self, app: &NSApplication) {
        let m = self.mtm();
        let menu = NSMenu::new(m);
        let group = |title: &str| {
            let item = NSMenuItem::new(m);
            item.setTitle(&s(title));
            menu.addItem(&item);
            let sub = NSMenu::new(m);
            sub.setTitle(&s(title));
            item.setSubmenu(Some(&sub));
            sub
        };
        let add = |menu: &NSMenu, title: &str, key: &str, tag: isize| {
            // SAFETY: choose: takes an NSMenuItem. Controller outlives menu dispatch.
            unsafe {
                let item = menu.addItemWithTitle_action_keyEquivalent(
                    &s(title),
                    Some(sel!(choose:)),
                    &s(key),
                );
                item.setTarget(Some(self));
                item.setTag(tag);
            }
        };
        let main = group("OpenRustDive");
        add(&main, "Welcome to OpenRustDive", "", WELCOME);
        add(&main, "Settings…", ",", SETTINGS);
        add(&main, "Accounts & Sign-In…", "", ACCOUNTS);
        add(&main, "Usage & Costs…", "", USAGE);
        add(&main, "Report an Issue…", "", ISSUE);
        add(&main, "Show or Hide Commands", "k", TOGGLE);
        add(&main, "Play or Pause Sample", "p", TRANSPORT);
        add(&main, "Stop Playback", ".", STOP);
        main.addItem(&NSMenuItem::separatorItem(m));
        // SAFETY: terminate: is AppKit's standard single-argument action.
        unsafe {
            main.addItemWithTitle_action_keyEquivalent(
                &s(language::text("Quit OpenRustDive")),
                Some(sel!(terminate:)),
                &s("q"),
            );
        }
        let edit = group("Edit");
        for (title, key, action) in [
            ("Cut", "x", sel!(cut:)),
            ("Copy", "c", sel!(copy:)),
            ("Paste", "v", sel!(paste:)),
            ("Select All", "a", sel!(selectAll:)),
        ] {
            // SAFETY: Standard one-argument actions handled by the first responder.
            unsafe {
                edit.addItemWithTitle_action_keyEquivalent(&s(title), Some(action), &s(key));
            }
        }
        let scenes = group("Preview");
        for (i, scene) in SCENES.iter().enumerate() {
            add(
                &scenes,
                scene.title(),
                &(i + 1).to_string(),
                (i + 1) as isize,
            );
        }
        let place = group("Position");
        for (i, name) in pages::PLACES.iter().enumerate() {
            add(&place, name, "", POSITION + i as isize)
        }
        app.setMainMenu(Some(&menu));
    }

    fn status_menu(&self) {
        let m = self.mtm();
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(26.);
        if let Some(button) = item.button(m) {
            let icon = NSImage::initWithData(
                NSImage::alloc(),
                &NSData::with_bytes(include_bytes!(
                    "../../../branding/OpenRustDiveLogo-transparent.png"
                )),
            )
            .unwrap();
            icon.setSize(NSSize::new(18., 18.));
            button.setImage(Some(&icon));
            button.setToolTip(Some(&s("OpenRustDive · Alpha Voice")));
            button.setAccessibilityLabel(Some(&s("OpenRustDive")));
        }
        let menu = NSMenu::new(m);
        let title = NSMenuItem::new(m);
        title.setTitle(&s("OpenRustDive  ·  Alpha Voice"));
        title.setEnabled(false);
        menu.addItem(&title);
        for (name, tag) in [
            ("Show or Hide Assistant", SHOW_PANEL),
            ("Play or Pause Sample", TRANSPORT),
            ("Stop Playback", STOP),
            ("Settings…", SETTINGS),
            ("Gemini Live…", vault::GEMINI),
            ("Stop Voice", voice_ui::END),
            ("Accounts & Sign-In…", ACCOUNTS),
            ("Usage & Costs…", USAGE),
            ("Report an Issue…", ISSUE),
        ] {
            if matches!(tag, SHOW_PANEL | SETTINGS | ISSUE) {
                menu.addItem(&NSMenuItem::separatorItem(m));
            }
            // SAFETY: The retained controller implements choose: for local menu items.
            unsafe {
                let entry = menu.addItemWithTitle_action_keyEquivalent(
                    &s(language::text(name)),
                    Some(sel!(choose:)),
                    &s(""),
                );
                entry.setTarget(Some(self));
                entry.setTag(tag);
            }
        }
        // SAFETY: AppKit implements terminate: in the responder chain.
        unsafe {
            menu.addItemWithTitle_action_keyEquivalent(
                &s(language::text("Quit OpenRustDive")),
                Some(sel!(terminate:)),
                &s(""),
            );
        }
        item.setMenu(Some(&menu));
        self.ui().status.get_or_init(|| item);
    }
}

fn main() {
    let start = Instant::now();
    let m = MainThreadMarker::new().expect("AppKit on main thread");
    if std::env::args().any(|a| a == "--agent") {
        language::load();
        autoreleasepool(|_| agent::panel::run(m));
        return;
    }
    let app = autoreleasepool(|_| NSApplication::sharedApplication(m));
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    let check = has("--verify") || has("--export");
    if check && has("--preview-tr") {
        language::preview_tr();
    } else if !check {
        language::load();
    }
    let controller = autoreleasepool(|_| {
        app.setActivationPolicy(if check {
            NSApplicationActivationPolicy::Accessory
        } else {
            NSApplicationActivationPolicy::Regular
        });
        // SAFETY: NSObject initializer, owned until the event loop exits.
        let c: Retained<Controller> =
            unsafe { msg_send![super(Controller::alloc(m).set_ivars(OnceCell::new())), init] };
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(m),
            rect(0., 0., 56., 56.),
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: Both windows have retained owners. Disable release-on-close
        // before presenting, so the secondary window can be safely reopened.
        let window = unsafe {
            let win = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(m),
                rect(0., 0., 544., 414.),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            );
            win.setReleasedWhenClosed(false);
            panel.setReleasedWhenClosed(false);
            win
        };
        window.center();
        panel.setTitle(&s("OpenRustDive · Offline Preview"));
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setFloatingPanel(true);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setHidesOnDeactivate(false);
        panel.setMovableByWindowBackground(true);
        let logo = NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(include_bytes!(
                "../../../branding/OpenRustDiveLogo-transparent.png"
            )),
        )
        .expect("brand PNG");
        c.ivars().get_or_init(|| Ui {
            panel,
            usage: Default::default(),
            vault: Default::default(),
            voice: Default::default(),
            test_mode: check || has("--live-check"),
            status: OnceCell::new(),
            window,
            logo,
            demo: Cell::default(),
            idle: Default::default(),
            last_frame: Cell::default(),
            anchor: Cell::default(),
            centered: Cell::new(true),
            timer: RefCell::default(),
            compact: RefCell::default(),
            started: Cell::new(start),

            ticks: Cell::default(),
            page: Cell::new(WELCOME),
            theme: Cell::default(),
            legacy: has("--legacy"),
            solid: has("--solid"),
            export: has("--export"),
            still: has("--still"),
        });
        c.ui()
            .window
            .setDelegate(Some(ProtocolObject::from_ref(&*c)));
        app.setDelegate(Some(ProtocolObject::from_ref(&*c)));
        // SAFETY: The workspace notification is delivered to the retained
        // controller on the main run loop and has one NSNotification argument.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserver_selector_name_object(
                    &c,
                    sel!(optionsChanged:),
                    Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                    None,
                );
        }
        c.menu(&app);
        app.finishLaunching();
        if has("--dark") {
            c.appearance(2)
        } else if has("--light") {
            c.appearance(1)
        }
        c.render(Some(4));
        if !check {
            c.status_menu();
            c.ui().panel.orderFrontRegardless();
            app.activate();
            if std::env::args_os().len() == 1 || has("--gemini") || has("--voice") {
                c.ui().panel.orderOut(None);
                c.show_page(vault::GEMINI);
            }
            if has("--accounts") {
                c.show_page(ACCOUNTS);
            }
            if has("--welcome") {
                c.show_page(WELCOME)
            }
            if has("--demo") || has("--live-check") {
                c.action(QUESTION)
            }
            if has("--live-check") {
                // SAFETY: This smoke test only observes our own demo and exits.
                unsafe { c.performSelector_withObject_afterDelay(sel!(checkPlayback:), None, 10.) }
            }
        }
        c.ui().panel.displayIfNeeded();
        println!(
            "main_to_panel_ms={:.3} visible={}",
            start.elapsed().as_secs_f64() * 1000.,
            !check
        );
        if check {
            // SAFETY: verify: takes nil and inspects only our own views.
            unsafe { c.performSelector_withObject_afterDelay(sel!(verify:), None, 0.1) }
        }
        c
    });
    app.run();
    drop(controller);
}
