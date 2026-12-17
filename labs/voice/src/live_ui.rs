use super::*;
use crate::vault::{self, Status};

pub const ESTIMATE: isize = 38;
pub const CALC: isize = 84;
pub const USAGE_LINK: isize = 85;
pub const KEYS_LINK: isize = 86;
pub const GITHUB: isize = 87;
pub const SECURITY_LINK: isize = 88;
const TOTAL: isize = 155;
const COUNTS: isize = 156;

// Only these constant destinations can ever reach the browser. No user
// content, API keys or issue text is concatenated into a URL.
pub fn open_in_browser(tag: isize) -> bool {
    let url = match tag {
        USAGE_LINK => "https://aistudio.google.com/usage",
        KEYS_LINK => "https://aistudio.google.com/apikey",
        GITHUB => "https://github.com/ayhan-gurbangeldiyev/openrustdive/issues/new",
        SECURITY_LINK => "https://github.com/ayhan-gurbangeldiyev/openrustdive/security/policy",
        _ => return false,
    };
    let Some(url) = objc2_foundation::NSURL::URLWithString(&s(url)) else {
        return false;
    };
    NSWorkspace::sharedWorkspace().openURL(&url)
}

impl Canvas<'_> {
    pub fn provider_icon(&self, name: &str, fallback: &str, x: f64, y: f64, size: f64) {
        let bytes: &[u8] = match name {
            "Gemini Live" => include_bytes!("../assets/gemini-color.png"),
            "Google AI Studio" => include_bytes!("../assets/aistudio.png"),
            "GPT-Live" | "Sign in with ChatGPT" | "OpenAI Realtime" => {
                include_bytes!("../assets/openai.png")
            }
            "Grok Voice" => include_bytes!("../assets/grok.png"),
            _ => {
                self.symbol(fallback, x, y, size, &NSColor::secondaryLabelColor());
                return;
            }
        };
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
        else {
            assert!(!self.owner.ui().test_mode, "unable to load {name} icon");
            self.symbol(fallback, x, y, size, &NSColor::secondaryLabelColor());
            return;
        };
        let mono = name != "Gemini Live";
        image.setTemplate(mono);
        let icon = NSImageView::imageViewWithImage(&image, self.owner.mtm());
        icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        if mono {
            icon.setContentTintColor(Some(&NSColor::labelColor()));
        }
        icon.setFrame(self.frame(x, y, size, size));
        self.root.addSubview(&icon);
    }
    pub fn gemini_page(&self) {
        let ui = self.owner.ui();
        let state = ui.vault.state.get();
        let present = state == Status::Present;
        let busy = state == Status::Busy;
        let confirm = state == Status::ConfirmDelete;
        self.provider_icon("Gemini Live", "sparkles", 33., 86., 39.);
        self.label("Gemini 4 Live", 87., 83., 310., 17., 0.28);
        self.detail("Türkçe sesli sohbet   ·   Apple Silicon", 87., 108., 270.);
        self.voice_button(
            "Ajan modu →",
            voice_ui::AGENT,
            self.frame(366., 87., 144., 38.),
            true,
        )
        .setEnabled(!busy);
        self.line(33., 144., 478.);
        self.provider_icon("Google AI Studio", "key.fill", 34., 163., 20.);
        self.label("Google AI Studio anahtarı", 62., 165., 245., 13., 0.24);
        self.button("Anahtar al ↗", KEYS_LINK, self.frame(379., 157., 134., 31.))
            .setBordered(false);
        for (i, (name, x, w)) in [
            (
                if language::turkish() {
                    "Sistem"
                } else {
                    "Auto"
                },
                358.,
                70.,
            ),
            ("EN", 430., 44.),
            ("TR", 476., 44.),
        ]
        .into_iter()
        .enumerate()
        {
            let frame = self.frame(x, 17., w, 29.);
            if i == language::choice() {
                self.tile(frame, 14., &amber().colorWithAlphaComponent(0.28));
            }
            let button = self.button(name, language::SYSTEM + i as isize, frame);
            button.setBordered(false);
            button.setEnabled(!busy && !confirm);
            button.setAccessibilityLabel(Some(&s(["System language", "English", "Türkçe"][i])));
        }
        let field = NSSecureTextField::initWithFrame(
            NSSecureTextField::alloc(self.owner.mtm()),
            self.frame(34., 195., 476., 30.),
        );
        field.setTag(vault::FIELD);
        field.setPlaceholderString(Some(&s(language::text(if present || confirm {
            "••••••••   Anahtar gizli"
        } else {
            "Gemini API anahtarını buraya yapıştır"
        }))));
        field.setAccessibilityLabel(Some(&s(language::text("Gemini API key"))));
        field.setEnabled(!(busy || confirm || present));
        self.root.addSubview(&field);
        self.tile(
            self.frame(34., 235., 476., 48.),
            12.,
            &amber().colorWithAlphaComponent(0.16),
        );
        self.label(state.label(), 45., 249., 457., 14., 0.31);
        self.detail(
            if present {
                "Türkçe sohbet → Bağlantıyı test et. Mikrofon kapalı kalır."
            } else {
                "Alan kayıttan sonra temizlenir. Anahtarı panodan da temizle."
            },
            34.,
            296.,
            476.,
        );
        let left = self.frame(34., 348., 128., 40.);
        let middle = self.frame(172., 348., 152., 40.);
        let right = self.frame(334., 348., 176., 40.);
        self.voice_button("Kullanım", USAGE, left, false)
            .setEnabled(!busy);
        if confirm {
            self.voice_button("Vazgeç", vault::CANCEL, middle, false);
            self.voice_button("Bu Mac’ten sil", vault::CONFIRM, right, false);
        } else if present {
            self.voice_button("Kaydı sil…", vault::DELETE, middle, false);
            self.voice_button("Türkçe sohbet →", voice_ui::PAGE, right, true);
        } else {
            self.voice_button("Kaydı kontrol et", vault::CHECK, middle, false)
                .setEnabled(!busy);
            self.voice_button(
                if busy {
                    "Bekleniyor…"
                } else {
                    "Anahtarı kaydet"
                },
                vault::SAVE,
                right,
                true,
            )
            .setEnabled(!busy);
        }
    }
    pub fn gemini_usage(&self) {
        let _ledger = &self.owner.ui().usage;
        self.tile(
            self.frame(30., 81., 484., 94.),
            16.,
            &amber().colorWithAlphaComponent(0.11),
        );
        self.detail("Estimated cost   ·   This session", 49., 96., 407.);
        self.label(
            if self.owner.ui().voice.attempted.get() {
                "See AI Studio"
            } else {
                "$0.00"
            },
            48.,
            117.,
            311.,
            30.,
            0.30,
        );
        self.provider_icon("Gemini Live", "sparkles", 449., 107., 38.);
        for (i, (label, value)) in [
            ("Gemini 4 Live", "Usage available in AI Studio".to_owned()),
            ("Billing", "Google project settings".into()),
            (
                "Google project total",
                "View usage in Google AI Studio".into(),
            ),
        ]
        .iter()
        .enumerate()
        {
            let y = 197. + i as f64 * 39.;
            self.label(label, 34., y, 191., 13., 0.23);
            self.detail(value, 225., y + 1., 290.);
            self.line(34., y + 26., 476.);
        }
        self.detail(
            "Other apps, credits and taxes are not included in this estimate.",
            34.,
            314.,
            480.,
        );
        self.button(
            "Gemini Key",
            vault::GEMINI,
            self.frame(27., 353., 121., 34.),
        );
        self.button(
            "Cost Calculator",
            ESTIMATE,
            self.frame(151., 353., 156., 34.),
        );
        self.primary(
            "Open AI Studio ↗",
            USAGE_LINK,
            self.frame(320., 353., 191., 34.),
        );
    }
    pub fn calculator(&self) {
        self.detail(
            "Gemini 4 Live   ·   Standard paid audio rates   ·   15 Dec 2026",
            34.,
            81.,
            480.,
        );
        for (i, (label, rate, default)) in [
            ("Input tokens", "$3.00 / 1M", "1500"),
            ("Output tokens", "$12.00 / 1M", "750"),
        ]
        .iter()
        .enumerate()
        {
            let x = 34. + i as f64 * 248.;
            self.label(label, x, 124., 130., 13., 0.22);
            self.detail(rate, x + 140., 125., 92.);
            let f = NSTextField::textFieldWithString(&s(default), self.owner.mtm());
            f.setFrame(self.frame(x, 151., 226., 28.));
            f.setAccessibilityLabel(Some(&s(label)));
            f.setTag(COUNTS + i as isize);
            self.root.addSubview(&f)
        }
        self.tile(
            self.frame(31., 203., 482., 90.),
            16.,
            &amber().colorWithAlphaComponent(0.11),
        );
        self.detail("Audio estimate in USD   ·   Example only", 49., 217., 437.);
        self.label("", 48., 239., 435., 23., 0.3).setTag(TOTAL);
        calculate(self.root);
        self.detail(
            "Excludes text, thinking, images and tools. No request is sent.",
            34.,
            311.,
            480.,
        );
        self.button(
            "Google usage ↗",
            USAGE_LINK,
            self.frame(28., 352., 161., 34.),
        );
        self.primary("Calculate", CALC, self.frame(352., 352., 159., 34.));
    }
}
pub fn calculate(root: &NSView) {
    let field = |tag| {
        root.viewWithTag(tag)
            .unwrap()
            .downcast::<NSTextField>()
            .unwrap()
    };
    let count = |tag| field(tag).stringValue().to_string().trim().parse::<u32>();
    let price = match (count(COUNTS), count(COUNTS + 1)) {
        (Ok(a), Ok(b)) => meter::usd(meter::example(a, b).estimate()),
        _ => "Enter whole token counts".to_owned(),
    };
    field(TOTAL).setStringValue(&s(&price));
}

pub fn verify_calculator(root: &NSView) {
    let field = |tag| {
        root.viewWithTag(tag)
            .unwrap()
            .downcast::<NSTextField>()
            .unwrap()
    };
    assert_eq!(field(TOTAL).stringValue().to_string(), "$0.01350");
    field(COUNTS).setStringValue(&s("-1"));
    calculate(root);
    assert_eq!(
        field(TOTAL).stringValue().to_string(),
        "Enter whole token counts"
    );
    field(COUNTS).setStringValue(&s("0"));
    calculate(root);
    assert_eq!(field(TOTAL).stringValue().to_string(), "$0.00900");
}
