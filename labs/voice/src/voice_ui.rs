use super::*;
use std::sync::atomic::Ordering;
pub const PAGE: isize = 39;
pub const GAME: isize = 95;
pub const BEGIN: isize = 92;
pub const CHECK_LIVE: isize = 94;
pub const END: isize = 93;
pub const AGENT: isize = 99;
const STATUS: isize = 302;
const LEVEL: isize = 303;
#[derive(Default)]
pub struct VoiceUi {
    session: RefCell<Option<voice::Session>>,
    message: Cell<Option<&'static str>>,
    pub play: Cell<bool>,
    pub attempted: Cell<bool>,
}
impl Canvas<'_> {
    pub fn voice_page(&self) {
        let voice = &self.owner.ui().voice;
        self.button("‹  Gemini", vault::GEMINI, self.frame(18., 15., 106., 32.))
            .setBordered(false);
        self.label("Gemini 4 Live", 193., 17., 220., 21., 0.3);
        self.line(24., 60., 496.);
        let live = voice.session.borrow().is_some();
        if !live {
            self.button("Ajan modu →", AGENT, self.frame(392., 15., 130., 32.))
                .setBordered(false);
        }
        self.provider_icon("Gemini Live", "mic.fill", 35., 83., 40.);
        let play = voice.play.get();
        self.label(
            if play {
                "Yıldıza ulaş"
            } else {
                "Türkçe sesli sohbet"
            },
            89.,
            80.,
            269.,
            20.,
            0.26,
        );
        if !live {
            self.voice_button(
                if play { "Sohbete dön" } else { "Sesli oyun" },
                GAME,
                self.frame(363., 81., 146., 36.),
                false,
            );
        }
        self.detail(
            if play {
                "Ses metne çevrilir   ·   5 dakika"
            } else {
                "Sesli yanıt   ·   En fazla 5 dakika"
            },
            90.,
            109.,
            400.,
        );
        self.tile(
            self.frame(32., 149., 480., 76.),
            16.,
            &amber().colorWithAlphaComponent(0.13),
        );
        self.label(
            voice
                .message
                .get()
                .unwrap_or("Hazır olduğunda oturumu başlat."),
            48.,
            161.,
            449.,
            14.,
            0.28,
        )
        .setTag(STATUS);
        self.detail(
            if play {
                "“Sağ”, “sol” veya “başa” de. Yalnızca oyun değişir."
            } else {
                "Kulaklık önerilir. Pencereyi kapatmak oturumu durdurur."
            },
            48.,
            192.,
            448.,
        )
        .setTag(LEVEL);
        self.detail(
            "Açıkken ortam sesi dahil tüm mikrofon sesi Google’a gönderilir.",
            35.,
            242.,
            480.,
        );
        self.detail(
            "Ücret uygulanabilir. Ücretsiz katmanda içerik ürün geliştirmede",
            35.,
            265.,
            480.,
        );
        self.detail(
            "kullanılabilir. Bu deneme için ücretsiz proje ve örnek veri kullan.",
            35.,
            284.,
            480.,
        );
        self.detail(
            "Bağlantı testi Google’a bağlanır. Mikrofonu açmaz.",
            35.,
            311.,
            480.,
        );
        if live {
            self.voice_button(
                "Oturumu durdur",
                END,
                self.frame(34., 348., 476., 42.),
                true,
            );
        } else {
            self.voice_button(
                "Bağlantıyı test et",
                CHECK_LIVE,
                self.frame(34., 348., 188., 42.),
                false,
            );
            self.voice_button(
                "Onayla ve mikrofonu aç",
                BEGIN,
                self.frame(234., 348., 276., 42.),
                true,
            );
        }
    }
}
impl Controller {
    /// Reopen this bundle as the agent panel. Only that mode sees the screen
    /// and proposes clicks, so it runs as its own process.
    pub fn open_agent(&self) {
        if self.ui().test_mode {
            return;
        }
        let bundle = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.ancestors().nth(3).map(std::path::Path::to_owned))
            .filter(|path| path.extension().is_some_and(|e| e == "app"));
        let opened = bundle.is_some_and(|path| {
            std::process::Command::new("/usr/bin/open")
                .arg("-n")
                .arg(path)
                .args(["--args", "--agent"])
                .status()
                .is_ok_and(|status| status.success())
        });
        if opened {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        } else {
            self.ui().voice.message.set(Some("Ajan modu açılamadı."));
            self.show_page(PAGE);
        }
    }
    pub fn stop_voice(&self) {
        let voice = &self.ui().voice;
        if let Some(session) = voice.session.borrow_mut().as_mut() {
            session.stop();
            voice.message.set(Some("Durduruluyor…"))
        }
    }
    pub fn voice_active(&self) -> bool {
        self.ui().voice.session.borrow().is_some()
    }
    pub fn begin_voice(&self, mode: voice::Mode) {
        let ui = self.ui();
        if ui.test_mode
            || ui.page.get() != PAGE
            || !ui.window.isVisible()
            || ui.window.isMiniaturized()
            || self.voice_active()
        {
            return;
        }
        let voice = &ui.voice;
        if mode != voice::Mode::Check && !ui.window.isKeyWindow() {
            voice
                .message
                .set(Some("Pencereyi öne al ve mikrofonu tekrar onayla."));
            self.show_page(PAGE);
            return;
        }
        voice.attempted.set(true);
        match voice::Session::start(mode) {
            Ok(session) => {
                voice.message.set(Some(if mode == voice::Mode::Check {
                    "Google bağlantısı deneniyor. Mikrofon kapalı."
                } else {
                    "İzin ve bağlantı kontrol ediliyor…"
                }));
                voice.session.replace(Some(session));
                self.show_page(PAGE);
                self.refresh_voice();
            }
            Err(msg) => {
                voice.message.set(Some(msg));
                self.show_page(PAGE);
            }
        }
    }
    pub fn refresh_voice(&self) {
        let ui = self.ui();
        let voice = &ui.voice;
        let visible = ui.window.isVisible() && ui.page.get() == PAGE && !ui.window.isMiniaturized();
        if !visible {
            self.stop_voice()
        }
        let Some(session) = voice.session.take() else {
            return;
        };
        if session.task.is_finished() {
            let check =
                session.mode == voice::Mode::Check && !session.state.stop.load(Ordering::Acquire);
            voice.message.set(Some(match session.task.join() {
                Ok(Ok(())) if check => "✓ Gemini Live bağlantısı kuruldu. Mikrofon kapalı.",
                Ok(Ok(())) => "Oturum durdu. Mikrofon kapalı.",
                Ok(Err(msg)) => msg,
                Err(_) => "Ses işlemi beklenmedik şekilde durdu.",
            }));
            if visible {
                self.show_page(PAGE)
            }
            return;
        }
        let state = &session.state;
        if visible && let Some(root) = ui.window.contentView() {
            let label = |tag, text: &str| {
                if let Some(field) = root
                    .viewWithTag(tag)
                    .and_then(|v| v.downcast::<NSTextField>().ok())
                {
                    field.setStringValue(&s(language::text(text)))
                }
            };
            if state.stop.load(Ordering::Acquire) {
                label(STATUS, "Durduruluyor…");
            } else if state.ready.load(Ordering::Acquire) {
                label(
                    STATUS,
                    if state.speaking.load(Ordering::Relaxed) {
                        "●  Mikrofon açık   ·   Gemini yanıtlıyor"
                    } else {
                        "●  Mikrofon açık   ·   Dinliyorum"
                    },
                );
                if let Some(game) = &state.game {
                    if let Ok(board) = game.try_lock() {
                        label(LEVEL, board.display());
                    }
                } else {
                    label(
                        LEVEL,
                        &format!(
                            "{} {} ms · {} {} · {} {} ms · {} {}",
                            if language::turkish() {
                                "Bağlantı"
                            } else {
                                "Setup"
                            },
                            state.setup_ms.load(Ordering::Acquire),
                            state.replies.load(Ordering::Relaxed),
                            if language::turkish() {
                                "yanıt"
                            } else {
                                "replies"
                            },
                            if language::turkish() {
                                "Tampon"
                            } else {
                                "Buffer"
                            },
                            state.wait_ms.load(Ordering::Relaxed),
                            state.gaps.load(Ordering::Relaxed),
                            if language::turkish() {
                                "boşalma"
                            } else {
                                "gaps"
                            }
                        ),
                    );
                }
            }
        }
        voice.session.replace(Some(session));
        // SAFETY: Main-loop selector accepts nil. Only one outstanding refresh per session.
        unsafe { self.performSelector_withObject_afterDelay(sel!(voiceTick:), None, 0.15) }
    }
}
