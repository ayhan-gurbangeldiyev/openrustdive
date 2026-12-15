//! Offline settings. Only explicit actions may open a browser or change Keychain.
use super::*;

struct Service {
    name: &'static str,
    icon: &'static str,
    kind: &'static str,
    access: &'static str,
    meter: &'static str,
    boundary: &'static str,
}

const SERVICES: [Service; 6] = [
    Service {
        name: "GPT-Live",
        icon: "waveform",
        kind: "OpenAI · Live conversation",
        access: "OpenAI API project and live voice session",
        meter: "Active and standby time, plus backend use",
        boundary: "Voice and backend work can incur separate charges.",
    },
    Service {
        name: "OpenAI Realtime",
        icon: "waveform.circle",
        kind: "OpenAI · Speech to speech",
        access: "OpenAI API project and session credentials",
        meter: "Audio and text tokens, plus transcription",
        boundary: "A ChatGPT sign-in alone does not enable this API.",
    },
    Service {
        name: "Gemini Live",
        icon: "sparkles",
        kind: "Google · Live conversation",
        access: "Gemini API project and your own API key",
        meter: "Model, tier and input / output usage",
        boundary: "Check the project tier and data terms before connecting.",
    },
    Service {
        name: "Grok Voice",
        icon: "waveform",
        kind: "xAI · Speech to speech",
        access: "Provider API account and short-lived token",
        meter: "Voice minutes, text inputs and tools",
        boundary: "Check the API balance and rates for the selected model.",
    },
    Service {
        name: "Sign in with ChatGPT",
        icon: "person.crop.circle",
        kind: "OpenAI · Account",
        access: "Browser sign-in and workspace consent",
        meter: "Plan access depends on the granted scope",
        boundary: "Plan usage needs separate consent. Voice access is unverified.",
    },
    Service {
        name: "Local models",
        icon: "desktopcomputer",
        kind: "On this Mac · Text",
        access: "A verified local server and model",
        meter: "Device resources and model terms",
        boundary: "No server is probed. Automatic cloud fallback is off.",
    },
];

impl Canvas<'_> {
    pub fn connection_page(&self, page: isize) {
        let (title, back, to) = match page {
            ACCOUNTS => ("Accounts & Sign-In", "Settings", SETTINGS),
            USAGE => ("Usage & Costs", "Settings", SETTINGS),
            ISSUE => ("Report an Issue", "Settings", SETTINGS),
            live_ui::ESTIMATE => ("Cost Calculator", "Usage", USAGE),
            _ => (
                SERVICES[(page - SERVICE) as usize].name,
                "Accounts",
                ACCOUNTS,
            ),
        };
        self.button(&format!("‹  {back}"), to, self.frame(18., 15., 106., 32.))
            .setBordered(false);
        let heading = self.label(title, 112., 19., 320., 19., 0.32);
        heading.setAlignment(NSTextAlignment::Center);
        self.line(24., 60., 496.);
        match page {
            ACCOUNTS => {
                let saved = self.owner.ui().vault.state.get() == vault::Status::Present;
                self.tile(
                    self.frame(28., 76., 488., 68.),
                    16.,
                    &amber().colorWithAlphaComponent(0.11),
                );
                self.provider_icon("Gemini Live", "sparkles", 43., 93., 34.);
                self.label("Gemini Live", 90., 87., 267., 16., 0.28);
                self.detail(
                    if saved {
                        "Key saved   ·   Test connection"
                    } else {
                        "Personal API key   ·   Turkish voice"
                    },
                    90.,
                    111.,
                    277.,
                );
                self.primary(
                    if saved { "Manage" } else { "Set up" },
                    vault::GEMINI,
                    self.frame(391., 93., 110., 34.),
                );
                self.detail("Unavailable in this preview", 34., 160., 468.);
                for (i, index) in [0, 1, 3, 4, 5].into_iter().enumerate() {
                    let service = &SERVICES[index];
                    let y = 184. + i as f64 * 43.;
                    self.provider_icon(service.name, service.icon, 39., y + 7., 24.);
                    self.label(service.name, 79., y + 10., 181., 14., 0.23);
                    self.detail(service.kind, 263., y + 11., 208.);
                    self.icon(
                        "chevron.right",
                        &format!("{} details", service.name),
                        SERVICE + index as isize,
                        self.frame(475., y + 2., 36., 34.),
                        &NSColor::secondaryLabelColor(),
                    );
                    if i < 4 {
                        self.line(79., y + 40., 425.);
                    }
                }
            }
            USAGE => self.gemini_usage(),
            vault::GEMINI => self.gemini_page(),
            live_ui::ESTIMATE => self.calculator(),
            ISSUE => self.issue_page(),
            _ => {
                let service = &SERVICES[(page - SERVICE) as usize];
                self.tile(
                    self.frame(28., 80., 488., 81.),
                    16.,
                    &amber().colorWithAlphaComponent(0.105),
                );
                self.provider_icon(service.name, service.icon, 47., 99., 40.);
                self.label("Unavailable in this preview", 101., 96., 391., 16., 0.29);
                self.detail(service.kind, 101., 121., 381.);
                for (i, (label, value)) in [
                    ("Access", service.access),
                    ("Usage basis", service.meter),
                    ("Connection", "Off   ·   No credentials stored"),
                ]
                .iter()
                .enumerate()
                {
                    let y = 182. + i as f64 * 42.;
                    self.label(label, 34., y, 135., 13., 0.25);
                    self.detail(value, 165., y + 1., 350.);
                    self.line(34., y + 28., 476.);
                }
                self.detail(service.boundary, 34., 315., 480.);
                self.button("Usage & Costs", USAGE, self.frame(28., 354., 146., 33.));
                let label = match page {
                    64 => "Sign in with ChatGPT",
                    65 => "Connect Local Model",
                    _ => "Connect Provider",
                };
                self.button(label, 120, self.frame(304., 354., 212., 33.))
                    .setEnabled(false);
            }
        }
    }

    fn issue_page(&self) {
        self.detail(
            "Public issue   ·   Leave out keys and personal data.",
            32.,
            73.,
            486.,
        );
        for (i, (name, hint)) in FIELDS.iter().enumerate() {
            let y = 103. + i as f64 * 34.;
            self.label(name, 32., y + 4., 117., 13., 0.23);
            let field = NSTextField::textFieldWithString(&s(""), self.owner.mtm());
            field.setFrame(self.frame(149., y, 363., 25.));
            field.setPlaceholderString(Some(&s(hint)));
            field.setAccessibilityLabel(Some(&s(name)));
            field.setTag(FIELD + i as isize);
            self.root.addSubview(&field);
        }
        self.line(32., 309., 480.);
        self.detail(
            "Copy the draft, then paste and review it on GitHub before posting.",
            32.,
            320.,
            483.,
        )
        .setTag(MESSAGE);
        self.button(
            "Security ↗",
            live_ui::SECURITY_LINK,
            self.frame(412., 65., 104., 32.),
        )
        .setBordered(false);
        self.button("Clear", CLEAR_ISSUE, self.frame(28., 355., 86., 34.));
        self.button("Copy Draft", COPY_ISSUE, self.frame(200., 355., 116., 34.));
        self.primary(
            "Copy & Open GitHub ↗",
            live_ui::GITHUB,
            self.frame(324., 355., 188., 34.),
        );
    }
}

const FIELD: isize = 101;
const MESSAGE: isize = 110;
const FIELDS: [(&str, &str); 6] = [
    ("Summary", "Brief description"),
    ("Steps", "How can we reproduce it?"),
    ("Expected", "What did you expect?"),
    ("Actual", "What happened instead?"),
    ("Mac (optional)", "macOS version and Apple chip, e.g. M2"),
    ("Build (optional)", "App version or Git revision"),
];

fn field(view: &NSView, tag: isize) -> Retained<NSTextField> {
    view.viewWithTag(tag)
        .unwrap()
        .downcast::<NSTextField>()
        .unwrap()
}
pub fn copy_issue(root: &NSView, board: &NSPasteboard, open: bool) {
    let message = field(root, MESSAGE);
    let mut draft = String::new();
    for (i, (name, _)) in FIELDS.iter().enumerate() {
        let value = field(root, FIELD + i as isize).stringValue().to_string();
        let value = value.trim();
        if value.is_empty() && i >= 4 {
            continue;
        }
        if value.is_empty() {
            message.setStringValue(&s(&format!("Fill in {name} before copying.")));
            return;
        }
        draft.push_str(&format!("## {name}\n{value}\n\n"));
    }
    if [
        "AIza",
        "AQ.",
        "github_pat_",
        "ghp_",
        "xai-",
        "Bearer ",
        "-----BEGIN",
    ]
    .iter()
    .any(|s| draft.contains(s))
        || draft
            .split(|c: char| !(c.is_ascii_alphanumeric() || "_.-".contains(c)))
            .any(|word| word.starts_with("sk-") && word.len() >= 16)
    {
        message.setStringValue(&s("Possible secret. Remove it before copying."));
        return;
    }
    board.clearContents();
    // SAFETY: The standard system string type is available on all supported macOS versions.
    let written = board.setString_forType(&s(draft.trim_end()), unsafe { NSPasteboardTypeString });
    message.setStringValue(&s(if written && open {
        if live_ui::open_in_browser(live_ui::GITHUB) {
            "Draft copied. Paste into GitHub to review. Nothing was posted."
        } else {
            "Draft copied. GitHub could not be opened."
        }
    } else if written {
        "Draft copied. Nothing was sent."
    } else {
        "Copy failed. Your draft is still here."
    }));
}

pub fn verify_issue(root: &NSView) {
    let board = NSPasteboard::pasteboardWithUniqueName();
    copy_issue(root, &board, false);
    assert!(
        field(root, MESSAGE)
            .stringValue()
            .to_string()
            .contains("Summary")
    );
    for i in 0..4 {
        field(root, FIELD + i).setStringValue(&s(&format!("Sample {i}")));
    }
    copy_issue(root, &board, false);
    // SAFETY: Only read this test's private, named pasteboard.
    let value = board
        .stringForType(unsafe { NSPasteboardTypeString })
        .unwrap()
        .to_string();
    assert_eq!(
        value,
        "## Summary\nSample 0\n\n## Steps\nSample 1\n\n## Expected\nSample 2\n\n## Actual\nSample 3"
    );
    field(root, FIELD + 4).setStringValue(&s("Synthetic Mac"));
    field(root, FIELD + 5).setStringValue(&s("task-build"));
    copy_issue(root, &board, false);
    // SAFETY: This named pasteboard is private to the test.
    let draft = board
        .stringForType(unsafe { NSPasteboardTypeString })
        .unwrap()
        .to_string();
    assert!(draft.contains("Synthetic Mac") && draft.contains("task-build"));
    field(root, FIELD).setStringValue(&s("AIza-synthetic-only"));
    copy_issue(root, &board, false);
    assert!(
        field(root, MESSAGE)
            .stringValue()
            .to_string()
            .contains("secret")
    );
    board.clearContents();
}
