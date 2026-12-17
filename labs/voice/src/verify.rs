//! In-process rendering only. Never sample a screen, window server or other app.
use super::*;

fn png(view: &NSView, folder: &str, name: &str) {
    view.layoutSubtreeIfNeeded();
    let bounds = view.bounds();
    let bitmap = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("bitmap");
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    // SAFETY: Empty properties are valid PNG options and contain no untyped values.
    let data = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .expect("PNG");
    let dir = std::path::Path::new(folder);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(format!("{name}.png")), data.to_vec()).unwrap();
}

impl Controller {
    // Exercise only this preview's status menu, with no global input.
    pub fn check_status_routes(&self) -> bool {
        let ui = self.ui();
        let Some(menu) = ui.status.get().and_then(|i| i.menu(self.mtm())) else {
            return false;
        };
        for page in [SETTINGS, ACCOUNTS, vault::GEMINI, USAGE, ISSUE] {
            let index = menu.indexOfItemWithTag(page);
            if index < 0 {
                return false;
            }
            menu.performActionForItemAtIndex(index);
            if ui.page.get() != page || !ui.window.isVisible() {
                return false;
            }
        }
        ui.window.orderOut(None);
        self.action(SHOW_PANEL);
        let hidden = !ui.panel.isVisible();
        self.action(SHOW_PANEL);
        hidden && ui.panel.isVisible()
    }
    pub fn verify_views(&self) {
        assert_eq!(meter::setup()["setup"]["model"], meter::MODEL);
        let export = std::env::args().any(|a| a == "--export");
        let u = self.ui();
        for (theme, label) in [(1, "light"), (2, "dark")] {
            self.appearance(theme);
            for i in 1..=10 {
                autoreleasepool(|_| {
                    if i == 10 {
                        self.action(STOP);
                        self.action(TOGGLE)
                    } else {
                        self.action(i)
                    }
                    let d = u.demo.get();
                    assert_eq!(
                        d.phase,
                        if i == 10 {
                            Idle
                        } else {
                            SCENES[i as usize - 1]
                        }
                    );
                    if d.timed().is_none() {
                        assert!(u.timer.borrow().is_none())
                    }
                    u.panel.displayIfNeeded();
                    if export {
                        // NSView caches omit the compositor. Export a translucent
                        // local fill for captions without sampling the desktop.
                        let (w, h) = dimensions(d);
                        u.panel.setFrame_display(rect(0., 0., w, h), false);
                        let root = self.panel_view(d, true);
                        u.panel.setContentView(Some(&root));
                        if let Some(c) = u.compact.borrow().clone() {
                            c.sample(0., true);
                            if d.phase == Listening {
                                c.sample(0.8, true);
                                png(&root, "previews", &format!("{label}-listening-start"));
                            }
                            if d.phase == Acting {
                                c.sample(0.75, true);
                            } else {
                                c.sample(3., false);
                            }
                        }
                        let name = if i == 10 {
                            "commands".to_string()
                        } else {
                            d.phase.title().to_ascii_lowercase().replace(' ', "-")
                        };
                        png(&root, "previews", &format!("{label}-{name}"));
                    }
                });
            }
            for (page, name) in [
                (WELCOME, "welcome"),
                (PROVIDERS, "providers"),
                (PRIVACY, "privacy"),
                (30, "models"),
                (31, "audio"),
                (32, "appearance"),
                (33, "permissions"),
                (34, "about"),
                (ACCOUNTS, "accounts"),
                (USAGE, "usage"),
                (live_ui::ESTIMATE, "calculator"),
                (ISSUE, "issue"),
                (60, "gpt-live"),
                (61, "realtime"),
                (62, "gemini"),
                (voice_ui::PAGE, "voice"),
                (63, "grok"),
                (64, "chatgpt"),
                (65, "local"),
            ] {
                autoreleasepool(|_| {
                    let v = self.page_view(page);
                    u.window.setContentView(Some(&v));
                    u.window.displayIfNeeded();
                    if export {
                        png(&v, "previews", &format!("{label}-{name}"))
                    }
                    if page == voice_ui::PAGE {
                        assert!(v.viewWithTag(voice_ui::GAME).is_some());
                        u.voice.play.set(true);
                        let game = self.page_view(page);
                        u.window.setContentView(Some(&game));
                        u.window.displayIfNeeded();
                        assert!(game.viewWithTag(voice_ui::BEGIN).is_some());
                        assert!(!self.voice_active());
                        if export {
                            png(&game, "previews", &format!("{label}-game"));
                        }
                        u.voice.play.set(false);
                    }
                    if page == vault::GEMINI {
                        assert!(
                            v.viewWithTag(vault::FIELD)
                                .unwrap()
                                .downcast::<NSSecureTextField>()
                                .unwrap()
                                .stringValue()
                                .is_empty()
                        );
                        assert!(v.viewWithTag(vault::SAVE).is_some());
                        assert!(v.viewWithTag(voice_ui::AGENT).is_some());
                        assert!(v.viewWithTag(voice_ui::PAGE).is_none());
                        let previous = u.vault.state.replace(vault::Status::Present);
                        let saved = self.page_view(page);
                        assert!(saved.viewWithTag(vault::SAVE).is_none());
                        assert!(saved.viewWithTag(voice_ui::PAGE).is_some());
                        assert!(
                            !saved
                                .viewWithTag(vault::FIELD)
                                .unwrap()
                                .downcast::<NSSecureTextField>()
                                .unwrap()
                                .isEnabled()
                        );
                        u.vault.state.set(previous);
                    } else if page >= SERVICE {
                        let connect = v.viewWithTag(120).unwrap().downcast::<NSButton>().unwrap();
                        assert!(!connect.isEnabled());
                    }
                    if page == live_ui::ESTIMATE {
                        live_ui::verify_calculator(&v);
                    }
                    if page == ISSUE {
                        connections::verify_issue(&v);
                    }
                })
            }
        }
        if export {
            // Render just our own sample views, independent of desktop contents.
            self.action(STOP);
            self.action(QUESTION);
            let mut frame = 0;
            while let Some((duration, _)) = u.demo.get().timed() {
                let root = u.panel.contentView().unwrap();
                let capsule = u.compact.borrow().clone().unwrap();
                for i in 0..(duration * 25.).round() as usize {
                    autoreleasepool(|_| {
                        capsule.sample(i as f64 / 25., true);
                        png(&root, "target/frames", &format!("sample-{frame:03}"));
                    });
                    frame += 1;
                }
                self.transition(Event::Advance);
            }
            println!("motion_frames={frame}");
        }
        for tag in POSITION..=POSITION + 4 {
            self.action(STOP);
            self.action(tag);
            let original = u.panel.frame();
            self.action(TOGGLE);
            if tag == POSITION + 4 {
                let expanded = u.panel.frame();
                assert!(
                    (expanded.origin.x + expanded.size.width / 2.
                        - original.origin.x
                        - original.size.width / 2.)
                        .abs()
                        < 1.
                );
                assert_eq!(
                    expanded.origin.y + expanded.size.height,
                    original.origin.y + original.size.height
                );
            }
            self.action(TOGGLE);
            assert_eq!(original, u.panel.frame());
        }
        // Exercise actual button selectors on this panel, without input events.
        let click = |tag| {
            let button = u
                .panel
                .contentView()
                .unwrap()
                .viewWithTag(tag)
                .unwrap()
                .downcast::<NSButton>()
                .unwrap();
            // SAFETY: This is our own live, retained demo button.
            unsafe { button.performClick(None) }
        };
        for tag in [8, 9] {
            self.action(tag);
            self.action(TOGGLE);
            assert!(u.panel.contentView().unwrap().viewWithTag(ISSUE).is_some());
        }
        self.action(5);
        assert_eq!(u.demo.get().phase, Acting);
        let action = u.compact.borrow().clone().unwrap();
        assert!(action.sample(0.75, true));
        u.panel.displayIfNeeded();
        assert!(!action.sample(1.51, true));
        self.action(STOP);
        click(QUESTION);
        assert!(u.demo.get().question);
        let capsule = u.compact.borrow().clone().unwrap();
        let mut widths = Vec::new();
        for t in [0., 0.8, 1.11, 1.5, 1.84, 2.25, 2.5, 3.] {
            capsule.sample(t, true);
            if [0.8, 1.5, 2.25, 3.].contains(&t) {
                widths.push(capsule.width());
            }
        }
        assert!(
            widths.windows(2).all(|pair| pair[0] < pair[1]),
            "{widths:?}"
        );
        println!("question widths (pt) {widths:?}");
        click(STOP);
        assert!(u.timer.borrow().is_none());
        self.action(TOGGLE);
        assert!(u.demo.get().expanded);
        click(PLAY);
        self.action(TRANSPORT);
        assert_eq!(u.demo.get().phase, Paused);
        click(RESUME);
        assert_eq!(u.demo.get().phase, Listening);
        click(STOP);
        assert!(u.timer.borrow().is_none());
        self.action(6);
        self.action(TRANSPORT);
        assert_eq!(u.demo.get().phase, Approval);
        click(PREVIEW);
        assert_eq!(u.demo.get().phase, Acting);
        self.action(STOP);
        for (name, tag) in [("toggle", TOGGLE), ("listen", PLAY), ("stop", STOP)] {
            let mut samples = Vec::new();
            for _ in 0..100 {
                autoreleasepool(|_| {
                    self.action(STOP);
                    if tag == STOP {
                        self.action(PLAY)
                    }
                    let start = Instant::now();
                    self.action(tag);
                    u.panel.displayIfNeeded();
                    samples.push(start.elapsed().as_secs_f64() * 1000.);
                });
            }
            samples.sort_by(f64::total_cmp);
            println!(
                "{name} n=100 p50_ms={:.3} p95_ms={:.3}",
                samples[49], samples[94]
            );
        }
        println!("PASS 9 scenes, commands, 19 pages, 2 themes, pause/resume/stop, preview");
    }
}
