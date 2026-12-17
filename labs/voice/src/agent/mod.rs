//! Agent mode: one Gemini Live session that hears the user, sees the main
//! display and proposes typed actions. Every action is shown in the panel and
//! runs only after the user approves it, unless the user turned on
//! auto-approve for this session. Sensitive actions always need approval.
//! Escape or the Stop button ends the session and discards pending proposals.
mod input;
mod log;
pub mod panel;
mod screen;

use crate::{audio, meter, voice};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use openrustdive_agent::{self as agent, Call, Outcome, Pending, Screen};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

pub type Result<T> = voice::Result<T>;
/// Agent sessions may run longer than chat sessions, but never unattended forever.
const LIMIT: Duration = Duration::from_secs(15 * 60);
const FRAME_EVERY: Duration = Duration::from_millis(1000);
const SETTLE: Duration = Duration::from_millis(400);
const LOG_LINES: usize = 6;

pub enum Decision {
    Approve(String),
    Reject(String),
}

#[derive(Default)]
pub struct Shared {
    pub voice: Arc<voice::Shared>,
    pub generation: AtomicU64,
    pub auto: AtomicBool,
    pub executing: AtomicBool,
    /// True only while the agent itself is pressing Escape.
    pub typing_escape: AtomicBool,
    pub status: Mutex<String>,
    pub pending: Mutex<Option<Pending>>,
    /// Global screen point of the pending click or scroll, for the preview marker.
    pub marker: Mutex<Option<(f64, f64)>>,
    pub log: Mutex<VecDeque<String>>,
    pub heard: Mutex<String>,
    pub said: Mutex<String>,
}

impl Shared {
    pub fn set_status(&self, text: impl Into<String>) {
        if let Ok(mut s) = self.status.lock() {
            *s = text.into();
        }
    }
    pub fn note(&self, line: impl Into<String>) {
        if let Ok(mut log) = self.log.lock() {
            log.push_back(line.into());
            while log.len() > LOG_LINES {
                log.pop_front();
            }
        }
    }
}

pub struct Session {
    pub shared: Arc<Shared>,
    pub task: std::thread::JoinHandle<Result<()>>,
    decisions: mpsc::UnboundedSender<Decision>,
    cancel: Option<oneshot::Sender<()>>,
}

impl Session {
    pub fn start(auto: bool) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        shared.auto.store(auto, Ordering::Release);
        shared.set_status(tr("Bağlanıyor…", "Connecting…"));
        let (cancel, cancelled) = oneshot::channel();
        let (decisions, rx) = mpsc::unbounded_channel();
        let state = shared.clone();
        let task = std::thread::Builder::new()
            .name("agent-session".into())
            .spawn(move || {
                objc2::rc::autoreleasepool(|_| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|_| "Oturum başlatılamadı.")?;
                    let result = runtime.block_on(async {
                        tokio::select! {biased;
                            _ = cancelled => Ok(()),
                            _ = tokio::time::sleep(LIMIT) => Err("15 dakika doldu. Oturum kapandı."),
                            value = run(&state, rx) => value,
                        }
                    });
                    log::line(&match &result {
                        Ok(()) => "session ended".to_owned(),
                        Err(why) => format!("session ended: {why}"),
                    });
                    // However the session ended, an action still running must stop too.
                    state.voice.stop.store(true, Ordering::Release);
                    result
                })
            })
            .map_err(|_| "Oturum başlatılamadı.")?;
        Ok(Self {
            shared,
            task,
            decisions,
            cancel: Some(cancel),
        })
    }

    pub fn decide(&self, decision: Decision) {
        let _ = self.decisions.send(decision);
    }

    pub fn stop(&mut self) {
        self.shared.generation.fetch_add(1, Ordering::AcqRel);
        self.shared.voice.stop.store(true, Ordering::Release);
        if let Ok(mut p) = self.shared.pending.lock() {
            *p = None;
        }
        if let Ok(mut m) = self.shared.marker.lock() {
            *m = None;
        }
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(());
        }
    }
}

pub fn tr(turkish: &'static str, english: &'static str) -> &'static str {
    if crate::language::turkish() {
        turkish
    } else {
        english
    }
}

fn setup() -> Value {
    let mut message = meter::setup();
    let s = &mut message["setup"];
    s["systemInstruction"] =
        json!({"parts": [{"text": agent::system_prompt(crate::language::turkish())}]});
    s["tools"] = agent::tools();
    s["inputAudioTranscription"] = json!({});
    s["outputAudioTranscription"] = json!({});
    // Without compression Google ends sessions that include video after 2 minutes.
    s["contextWindowCompression"] = json!({"slidingWindow": {}});
    message
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn send(socket: &mut Socket, value: &Value) -> Result<()> {
    tokio::time::timeout(
        Duration::from_secs(2),
        socket.send(Message::text(value.to_string())),
    )
    .await
    .map_err(|_| "Gönderim zaman aşımına uğradı.")?
    .map_err(|_| "Bağlantı kapandı. Oturum sona erdi.")
}

struct Loop<'a> {
    state: &'a Arc<Shared>,
    socket: Socket,
    queue: VecDeque<Call>,
    screen: Option<Screen>,
    last_frame: u64,
    mic: mpsc::Receiver<audio::Samples>,
}

async fn send_audio<S>(sink: &mut S, pcm: audio::Samples) -> Result<()>
where
    S: futures_util::Sink<Message> + Unpin,
{
    tokio::time::timeout(Duration::from_millis(300), sink.send(voice::packet(pcm)))
        .await
        .map_err(|_| "Ses gönderimi zaman aşımına uğradı.")?
        .map_err(|_| "Bağlantı kapandı.")
}

/// Wait for `work` while microphone audio keeps flowing to the model, so
/// screenshots and actions neither cut speech nor overflow the capture queue.
async fn relaying<S, T>(
    mic: &mut mpsc::Receiver<audio::Samples>,
    sink: &mut S,
    work: impl Future<Output = T>,
) -> Result<T>
where
    S: futures_util::Sink<Message> + Unpin,
{
    tokio::pin!(work);
    loop {
        tokio::select! {
            out = &mut work => return Ok(out),
            Some(pcm) = mic.recv() => send_audio(sink, pcm).await?,
        }
    }
}

impl Loop<'_> {
    async fn frame(&mut self, force: bool) -> Result<()> {
        let frame = match relaying(&mut self.mic, &mut self.socket, screen::capture()).await? {
            Ok(frame) => frame,
            Err(msg) => {
                log::line(&format!("capture failed: {msg}"));
                self.state.set_status(msg);
                return Ok(());
            }
        };
        let mut h = DefaultHasher::new();
        frame.jpeg.hash(&mut h);
        let digest = h.finish();
        self.screen = Some(frame.screen);
        if !force && digest == self.last_frame {
            return Ok(());
        }
        self.last_frame = digest;
        log::line(&format!("frame bytes={}", frame.jpeg.len()));
        let msg = json!({"realtimeInput": {"video": {
            "mimeType": "image/jpeg",
            "data": STANDARD.encode(&frame.jpeg),
        }}});
        send(&mut self.socket, &msg).await
    }

    async fn respond(&mut self, call: &Call, outcome: Outcome) -> Result<()> {
        let line = match (&outcome, &call.action) {
            (Outcome::Done, Ok(a)) => {
                format!("✓ {}", agent::describe(a, crate::language::turkish()))
            }
            (Outcome::Rejected(why), _) => format!("✗ {} ({why})", call.name),
            (Outcome::Failed(why), _) => format!("! {} ({why})", call.name),
            _ => call.name.clone(),
        };
        self.state.note(line);
        log::line(&format!(
            "result {}: {}",
            log::call(call),
            match &outcome {
                Outcome::Done => "done",
                Outcome::Rejected(why) => why,
                Outcome::Failed(_) => "failed",
            }
        ));
        send(
            &mut self.socket,
            &agent::response(&call.id, &call.name, &outcome),
        )
        .await
    }

    async fn execute(&mut self, call: Call) -> Result<()> {
        let Ok(action) = call.action.clone() else {
            return self.respond(&call, Outcome::Rejected("invalid")).await;
        };
        let own_escape = matches!(action, agent::Action::PressKey(agent::Key::Escape, _));
        self.state
            .typing_escape
            .store(own_escape, Ordering::Release);
        self.state.executing.store(true, Ordering::Release);
        self.state.set_status(tr("Uygulanıyor…", "Acting…"));
        let screen = self.screen;
        let voice_state = self.state.voice.clone();
        let work = async move {
            let result = tokio::task::spawn_blocking(move || {
                input::execute(&action, screen, &voice_state.stop)
            })
            .await
            .unwrap_or_else(|_| Err("executor panicked".into()));
            tokio::time::sleep(SETTLE).await;
            result
        };
        let result = relaying(&mut self.mic, &mut self.socket, work).await?;
        self.state.executing.store(false, Ordering::Release);
        self.state.typing_escape.store(false, Ordering::Release);
        if self.state.voice.stop.load(Ordering::Acquire) {
            return Err("Durduruldu.");
        }
        // Show the model the result before telling it the action finished.
        self.frame(true).await?;
        let outcome = match result {
            Ok(()) => Outcome::Done,
            Err(e) => Outcome::Failed(e),
        };
        self.respond(&call, outcome).await?;
        self.state.set_status(tr("Dinliyor", "Listening"));
        Ok(())
    }

    /// Start the next queued call: reject invalid ones, run auto-approved ones,
    /// and park the rest for the user's decision.
    async fn advance(&mut self) -> Result<()> {
        while self.state.pending.lock().map_err(|_| "kilit")?.is_none() {
            let Some(call) = self.queue.pop_front() else {
                return Ok(());
            };
            let action = match &call.action {
                Ok(action) => action.clone(),
                Err(rejection) => {
                    let why = rejection.message();
                    self.respond(&call, Outcome::Rejected(why)).await?;
                    continue;
                }
            };
            if self.state.auto.load(Ordering::Acquire) && !agent::always_confirm(&action) {
                self.execute(call).await?;
                continue;
            }
            let point = match (&action, self.screen) {
                (
                    agent::Action::Click { x, y, .. } | agent::Action::Scroll { x, y, .. },
                    Some(s),
                ) => Some(s.to_points(*x, *y)),
                _ => None,
            };
            *self.state.marker.lock().map_err(|_| "kilit")? = point;
            let generation = self.state.generation.load(Ordering::Acquire);
            *self.state.pending.lock().map_err(|_| "kilit")? = Some(Pending::new(call, generation));
            self.state
                .set_status(tr("Onayını bekliyor", "Waiting for your approval"));
        }
        Ok(())
    }

    async fn decide(&mut self, decision: Decision) -> Result<()> {
        let (id, approve) = match decision {
            Decision::Approve(id) => (id, true),
            Decision::Reject(id) => (id, false),
        };
        let pending = {
            let mut slot = self.state.pending.lock().map_err(|_| "kilit")?;
            match slot.as_ref() {
                Some(p) if p.call.id == id => slot.take(),
                _ => None,
            }
        };
        *self.state.marker.lock().map_err(|_| "kilit")? = None;
        let Some(pending) = pending else {
            return Ok(());
        };
        let fresh = pending.redeemable(
            self.state.generation.load(Ordering::Acquire),
            Instant::now(),
        );
        if approve && fresh {
            self.execute(pending.call).await?;
        } else {
            let why = if approve {
                "approval expired"
            } else {
                "the user rejected this action"
            };
            self.respond(&pending.call, Outcome::Rejected(why)).await?;
            self.state.set_status(tr("Dinliyor", "Listening"));
        }
        self.advance().await
    }

    async fn expire(&mut self) -> Result<()> {
        let generation = self.state.generation.load(Ordering::Acquire);
        let expired = {
            let mut slot = self.state.pending.lock().map_err(|_| "kilit")?;
            match slot.as_ref() {
                Some(p) if !p.redeemable(generation, Instant::now()) => slot.take(),
                _ => None,
            }
        };
        if let Some(p) = expired {
            *self.state.marker.lock().map_err(|_| "kilit")? = None;
            self.respond(&p.call, Outcome::Rejected("approval expired"))
                .await?;
            self.advance().await?;
        }
        Ok(())
    }

    fn cancel(&mut self, ids: &[String]) -> Result<()> {
        self.queue.retain(|c| !ids.contains(&c.id));
        let mut slot = self.state.pending.lock().map_err(|_| "kilit")?;
        if slot.as_ref().is_some_and(|p| ids.contains(&p.call.id)) {
            *slot = None;
            *self.state.marker.lock().map_err(|_| "kilit")? = None;
        }
        Ok(())
    }

    fn transcripts(&self, value: &Value) {
        let content = &value["serverContent"];
        for (key, slot, who) in [
            ("inputTranscription", &self.state.heard, tr("Sen", "You")),
            ("outputTranscription", &self.state.said, "OpenRustDive"),
        ] {
            if let Some(text) = content[key]["text"].as_str()
                && let Ok(mut s) = slot.lock()
            {
                s.push_str(text);
                if s.chars().count() > 160 {
                    let keep: String = s.chars().skip(s.chars().count() - 160).collect();
                    *s = keep;
                }
            }
            if content["turnComplete"] == true
                && let Ok(mut s) = slot.lock()
                && !s.trim().is_empty()
            {
                self.state.note(format!("{who}: {}", s.trim()));
                s.clear();
            }
        }
    }
}

async fn run(state: &Arc<Shared>, mut decisions: mpsc::UnboundedReceiver<Decision>) -> Result<()> {
    voice::request_permission().await?;
    // Ask for both at once, so one restart is enough.
    let screen = input::screen_granted(true);
    let control = input::accessibility_granted(true);
    log::line(&format!("start screen={screen} accessibility={control}"));
    match (screen, control) {
        (true, true) => {}
        (false, true) => {
            input::open_privacy_pane("Privacy_ScreenCapture");
            return Err(tr(
                "Ekran Kaydı izni gerekli. Ayarlar'da izin ver, sonra uygulamayı kapatıp aç.",
                "Screen Recording is required. Allow it in Settings, then reopen the app.",
            ));
        }
        (true, false) => {
            return Err(tr(
                "Erişilebilirlik izni gerekli. Ayarlar'da izin ver, sonra tekrar Başlat'a bas.",
                "Accessibility is required. Allow it in Settings, then press Start again.",
            ));
        }
        (false, false) => {
            return Err(tr(
                "Ekran Kaydı ve Erişilebilirlik izni gerekli. İkisine de izin ver, uygulamayı kapatıp aç.",
                "Screen Recording and Accessibility are required. Allow both, then reopen the app.",
            ));
        }
    }
    let voice_state = state.voice.clone();
    let socket = voice::connect_with(&voice_state, setup()).await?;
    // 64 frames is 1.28 s of audio; `relaying` keeps it from filling.
    let (input, mic) = mpsc::channel(64);
    let (speaker, output) = mpsc::channel(96);
    let _streams = audio::streams(&voice_state, input, output)?;
    voice_state.ready.store(true, Ordering::Release);
    log::line("connected, setup accepted");
    let mut l = Loop {
        state,
        socket,
        queue: VecDeque::new(),
        screen: None,
        last_frame: 0,
        mic,
    };
    l.frame(true).await?;
    state.set_status(tr("Dinliyor", "Listening"));
    let mut frames = tokio::time::interval(FRAME_EVERY);
    let mut check = tokio::time::interval(Duration::from_millis(250));
    loop {
        tokio::select! {
            _ = check.tick() => {
                if voice_state.stop.load(Ordering::Acquire) { return Ok(()) }
                if voice_state.failed.load(Ordering::Acquire) {
                    return Err("Mikrofon izni veya ses bağlantısı kesildi.");
                }
                l.expire().await?;
            }
            _ = frames.tick() => {
                let idle = l.state.pending.lock().map_err(|_| "kilit")?.is_none();
                if idle && !l.state.executing.load(Ordering::Acquire) {
                    l.frame(false).await?;
                }
            }
            data = l.mic.recv() => {
                if voice_state.stop.load(Ordering::Acquire) { return Ok(()) }
                send_audio(&mut l.socket, data.ok_or("Mikrofon kapandı.")?).await?;
            }
            Some(decision) = decisions.recv() => l.decide(decision).await?,
            result = l.socket.next() => {
                let message = result.ok_or("Bağlantı kapandı.")?.map_err(|_| "Bağlantı kapandı.")?;
                if let Message::Close(Some(frame)) = &message {
                    log::line(&format!("server closed code={}", u16::from(frame.code)));
                }
                let Some(value) = voice::decode(message)? else { continue };
                if let Some(seen) = log::server(&value) {
                    log::line(&format!("server {seen}"));
                }
                if let Some(calls) = agent::parse_tool_call(&value) {
                    for call in &calls {
                        log::line(&format!("proposed {}", log::call(call)));
                    }
                    l.queue.extend(calls);
                    l.advance().await?;
                } else if value.get("toolCallCancellation").is_some() {
                    l.cancel(&agent::cancelled_ids(&value))?;
                    l.advance().await?;
                } else {
                    l.transcripts(&value);
                    voice::process(&value, &voice_state, &speaker)?;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_is_sent_during_screenshots_and_actions() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (tx, mut mic) = mpsc::channel(4);
            let (sent, mut received) = mpsc::unbounded_channel();
            let mut sink = Box::pin(futures_util::sink::unfold(
                sent,
                |sent, message: Message| async move {
                    sent.send(message).map_err(|_| ())?;
                    Ok::<_, ()>(sent)
                },
            ));
            // Far more frames than the queue holds must all reach the sink in order.
            let work = async move {
                for n in 0..40 {
                    tx.send([n; audio::FRAME]).await.unwrap();
                }
                while tx.capacity() < 4 {
                    tokio::task::yield_now().await;
                }
                7
            };
            assert_eq!(relaying(&mut mic, &mut sink, work).await, Ok(7));
            for n in 0..40 {
                assert_eq!(
                    received.try_recv().unwrap(),
                    voice::packet([n; audio::FRAME])
                );
            }
            assert!(received.try_recv().is_err());
        });
    }
}
