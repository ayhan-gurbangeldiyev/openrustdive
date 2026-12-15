//! Optional setup and session-local settings. No auth, permission or device APIs.
use super::*;
pub const PLACES: [&str; 5] = ["Right", "Left", "Bottom Right", "Bottom Left", "Top Center"];

impl Controller {
    pub fn show_page(&self, page: isize) {
        let u = self.ui();
        let win = &u.window;
        win.setTitle(&s(if page < SETTINGS {
            "OpenRustDive · Preview"
        } else {
            "OpenRustDive Settings · Preview"
        }));
        if u.page.get() == vault::GEMINI && page != vault::GEMINI {
            self.clear_key();
        }
        let animate = win.isVisible()
            && u.page.get() != page
            && !u.still
            && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        let next = self.page_view(page);
        if animate {
            next.setWantsLayer(true);
            next.setAlphaValue(0.55);
        }
        win.setContentView(Some(&next));
        if animate {
            NSAnimationContext::beginGrouping();
            let context = NSAnimationContext::currentContext();
            context.setDuration(0.16);
            context.setAllowsImplicitAnimation(true);
            next.setAlphaValue(1.);
            NSAnimationContext::endGrouping();
        }
        u.page.set(page);
        NSApplication::sharedApplication(self.mtm()).activate();
        win.makeKeyAndOrderFront(None);
    }

    pub fn page_view(&self, page: isize) -> Retained<NSView> {
        let root = view(self.mtm(), 544., 414.);
        let c = Canvas {
            root: &root,
            owner: self,
        };
        c.tile(root.bounds(), 0., &NSColor::windowBackgroundColor());
        if page == voice_ui::PAGE {
            c.voice_page()
        } else if page < SETTINGS {
            c.onboarding(page)
        } else if page >= ACCOUNTS {
            c.connection_page(page)
        } else {
            c.settings(page)
        }
        root
    }
}

impl Canvas<'_> {
    fn centered(&self, text: &str, y: f64, size: f64, weight: f64) {
        let v = self.label(text, 0., y, 544., size, weight);
        v.setAlignment(NSTextAlignment::Center);
        if size < 16. {
            v.setTextColor(Some(&NSColor::secondaryLabelColor()))
        }
    }

    fn onboarding(&self, page: isize) {
        let orange = amber();
        let quiet = NSColor::secondaryLabelColor();
        let (next, title) = match page {
            WELCOME => {
                self.emblem(215., 47., 114.);
                for i in 0..17 {
                    let h = [
                        4., 6., 12., 7., 17., 28., 12., 24., 42., 20., 10., 19., 32., 12., 7., 10.,
                        4.,
                    ][i];
                    for sign in [-1., 1.] {
                        self.tile(
                            self.frame(270. + sign * (74. + 8. * i as f64), 104. - h * 0.5, 4., h),
                            2.,
                            &orange.colorWithAlphaComponent(0.9 - i as f64 * 0.042),
                        );
                    }
                }
                self.centered("Welcome to OpenRustDive", 179., 27., 0.32);
                self.centered("Your computer. Your models. Your control.", 223., 15., 0.);
                self.centered(
                    "Try the floating assistant with a sample command.",
                    270.,
                    13.,
                    0.,
                );
                self.centered("No account or permissions needed.", 290., 13., 0.);
                (PROVIDERS, "Continue")
            }
            PROVIDERS => {
                self.label("Choose a provider", 34., 24., 475., 24., 0.32);
                self.detail("Only the offline sample is available here.", 35., 63., 470.);
                for (i, (icon, name)) in [
                    ("play.circle.fill", "Offline sample"),
                    ("waveform", "Gemini Live"),
                    ("waveform.circle", "OpenAI Realtime"),
                    ("waveform", "GPT-Live"),
                    ("waveform", "Grok Voice"),
                    ("person.crop.circle", "Sign in with ChatGPT"),
                    ("desktopcomputer", "Local models"),
                ]
                .iter()
                .enumerate()
                {
                    let y = 87. + i as f64 * 36.;
                    if i == 0 {
                        self.tile(
                            self.frame(31., y, 482., 35.),
                            13.,
                            &orange.colorWithAlphaComponent(0.13),
                        )
                    }
                    self.provider_icon(name, icon, 43., y + 6., 24.);
                    self.label(name, 80., y + 9., 265., 14., 0.22);
                    self.detail(
                        if i == 0 {
                            "Selected · Offline"
                        } else {
                            "Unavailable"
                        },
                        383.,
                        y + 10.,
                        124.,
                    );
                }
                (PRIVACY, "Continue")
            }
            _ => {
                self.label("Privacy & permissions", 34., 24., 480., 24., 0.32);
                self.detail(
                    "You can leave your Mac’s permissions unchanged.",
                    35.,
                    63.,
                    470.,
                );
                for (i, (icon, name, detail)) in [
                    (
                        "mic.slash",
                        "Microphone & audio",
                        "Gemini sends microphone audio while a voice session is on.",
                    ),
                    (
                        "rectangle.slash",
                        "Screen & controls",
                        "This preview can’t read your screen or operate other apps.",
                    ),
                    (
                        "lock.shield",
                        "Accounts & data",
                        "Optional Gemini key in Keychain. API charges may apply.",
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let y = 111. + i as f64 * 78.;
                    self.symbol(icon, 35., y, 28., &orange);
                    self.label(name, 79., y, 428., 15., 0.24);
                    self.detail(detail, 79., y + 24., 428.);
                }
                (START, "Play sample")
            }
        };
        self.line(30., 345., 484.);
        for j in 0..3 {
            self.tile(
                self.frame(254. + j as f64 * 14., 375., 7., 7.),
                3.5,
                if j == page - WELCOME { &orange } else { &quiet },
            );
        }
        self.button(
            if page == WELCOME {
                "Try sample"
            } else {
                "Back"
            },
            if page == WELCOME { START } else { page - 1 },
            self.frame(25., 361., 130., 34.),
        );
        self.primary(title, next, self.frame(385., 361., 132., 34.));
    }

    fn settings(&self, page: isize) {
        let tabs = ["Models", "Audio & Keys", "Appearance", "Privacy", "About"];
        for (i, title) in tabs.iter().enumerate() {
            let tag = SETTINGS + i as isize;
            let b = self.button(
                title,
                tag,
                self.frame(13. + 104. * i as f64, 16., 102., 32.),
            );
            if tag == page {
                b.setBezelColor(Some(&amber()))
            } else {
                b.setBordered(false)
            }
        }
        self.line(25., 63., 494.);
        let row = |i: usize, name: &str, detail: &str| {
            let y = 136. + i as f64 * 47.;
            self.label(name, 34., y, 178., 13., 0.24);
            self.detail(detail, 205., y + 1., 313.);
            self.line(34., y + 30., 476.);
        };
        let heading = |t: &str| {
            self.label(t, 34., 86., 480., 21., 0.3);
        };
        match page {
            30 => {
                heading("Models & usage");
                row(0, "Voice model", "Gemini 4 Live · Optional Turkish session");
                row(1, "Reasoning model", "Scripted examples · No inference");
                row(2, "Profiles", "Fast  /  Think  /  Local   ·   Unavailable");
                row(3, "Provider usage", "Check your Google AI Studio project");
                self.button(
                    "Accounts & Sign-In",
                    ACCOUNTS,
                    self.frame(30., 346., 175., 34.),
                );
                self.button("Usage & Costs", USAGE, self.frame(209., 346., 144., 34.));
                self.button("Report an Issue", ISSUE, self.frame(357., 346., 157., 34.));
            }
            31 => {
                heading("Audio & keyboard shortcuts");
                row(
                    0,
                    "Input / output",
                    "Default Mac audio · Voice session only",
                );
                row(1, "Commands / playback", "⌘K   /   ⌘P");
                row(2, "Stop playback", "⌘.    ·    In this app only");
                row(3, "Preview a state", "⌘1 – ⌘9");
                row(4, "Settings / quit", "⌘,    /    ⌘Q");
            }
            32 => {
                heading("Appearance");
                self.label("Color scheme", 34., 138., 460., 13., 0.24);
                for (i, text) in ["System", "Light", "Dark"].iter().enumerate() {
                    let tag = THEME + i as isize;
                    let frame = self.frame(30. + i as f64 * 162., 163., 155., 32.);
                    if self.owner.ui().theme.get() == i as isize {
                        self.primary(&format!("✓  {text}"), tag, frame)
                    } else {
                        self.button(text, tag, frame);
                    }
                }
                self.label("Panel position", 34., 222., 460., 13., 0.24);
                for (i, text) in PLACES.iter().enumerate() {
                    self.button(
                        text,
                        POSITION + i as isize,
                        self.frame(14. + i as f64 * 103., 247., 102., 32.),
                    );
                }
                self.detail(
                    "Drag the emblem to fine-tune the position. Changes last until quit.",
                    34.,
                    304.,
                    479.,
                );
                self.detail(
                    "Motion and transparency follow macOS accessibility settings.",
                    34.,
                    329.,
                    479.,
                );
            }
            33 => {
                heading("Privacy & permissions");
                row(0, "Microphone", "Only after starting Gemini Voice");
                row(1, "Screen recording", "Not requested");
                row(2, "Accessibility control", "Not requested");
                row(3, "Network & accounts", "Gemini Live · Optional microphone");
                row(4, "History", "No saved commands or transcripts");
            }
            _ => {
                self.emblem(34., 89., 80.);
                self.label("OpenRustDive", 131., 100., 355., 24., 0.31);
                self.detail("Built in Rust. Designed for speed.", 132., 136., 360.);
                row(2, "Founder", "Ayhan Gurbangeldiyev");
                row(
                    3,
                    "Contributors",
                    "OpenRustDive contributors · MIT OR Apache-2.0",
                );
                self.button("Welcome Tour", WELCOME, self.frame(31., 341., 145., 34.));
            }
        }
    }
}
