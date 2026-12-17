//! One foreground voice session. Chat mode has no tools or screen; agent mode (see `agent`) adds both through `connect_with`.
use super::{audio, meter, vault};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::timeout,
};
use tokio_tungstenite::tungstenite::{
    Message, client::IntoClientRequest, protocol::WebSocketConfig,
};
pub type Result<T> = std::result::Result<T, &'static str>;
const ENDPOINT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
const DISCONNECTED: &str = "Bağlantı kapandı. Oturum sona erdi.";
const INVALID: &str = "Beklenmeyen Gemini yanıtı. Oturum durdu.";
pub const LIMIT: Duration = Duration::from_secs(300);
#[derive(Default)]
pub struct Shared {
    pub stop: AtomicBool,
    pub failed: AtomicBool,
    pub epoch: AtomicUsize,
    pub level: AtomicUsize,
    pub wait_ms: AtomicUsize,
    pub gaps: AtomicUsize,
    pub setup_ms: AtomicUsize,
    pub game: Option<std::sync::Mutex<crate::game::Trail>>,
    pub ready: AtomicBool,
    pub replies: AtomicUsize,
    pub speaking: AtomicBool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Check,
    Talk,
    Game,
}
pub struct Session {
    pub mode: Mode,
    pub state: Arc<Shared>,
    pub task: std::thread::JoinHandle<Result<()>>,
    cancel: Option<oneshot::Sender<()>>,
}
impl Session {
    pub fn stop(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(());
        }
    }
    pub fn start(mode: Mode) -> Result<Self> {
        let state = Arc::new(Shared {
            game: (mode == Mode::Game).then(Default::default),
            ..Default::default()
        });
        let shared = state.clone();
        let (tx, rx) = oneshot::channel();
        let task = std::thread::Builder::new()
            .name("voice-session".into())
            .spawn(move || {
                objc2::rc::autoreleasepool(|_| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|_| "Ses oturumu başlatılamadı.")?;
                    runtime.block_on(async {
                        tokio::select! {biased;
                        _=rx=>Ok(()),
                        _=tokio::time::sleep(LIMIT)=>Err("5 dakika doldu. Oturum kapandı."),
                        value=run(&shared,mode)=>value,
                        }
                    })
                })
            })
            .map_err(|_| "Oturum başlatılamadı.")?;
        Ok(Self {
            mode,
            state,
            task,
            cancel: Some(tx),
        })
    }
}
pub(super) fn microphone() -> Result<AVAuthorizationStatus> {
    // SAFETY: The SDK's audio media type is an immutable framework constant.
    unsafe {
        Ok(AVCaptureDevice::authorizationStatusForMediaType(
            AVMediaTypeAudio.ok_or("Mikrofon desteği bulunamadı.")?,
        ))
    }
}
pub(super) async fn request_permission() -> Result<()> {
    if microphone()? == AVAuthorizationStatus::NotDetermined {
        let (tx, mut rx) = mpsc::channel(1);
        let callback = block2::RcBlock::new(move |ok: objc2::runtime::Bool| {
            let _ = tx.try_send(ok.as_bool());
        });
        // SAFETY: AVFoundation copies this completion block. It owns the channel only.
        unsafe {
            AVCaptureDevice::requestAccessForMediaType_completionHandler(
                AVMediaTypeAudio.ok_or("Ses girişi bulunamadı.")?,
                &callback,
            );
        }
        if rx.recv().await != Some(true) {
            return Err("Mikrofon izni verilmedi.");
        }
    }
    if microphone()? != AVAuthorizationStatus::Authorized {
        return Err("Sistem Ayarları → Gizlilik ve Güvenlik → Mikrofon");
    }
    Ok(())
}
fn setup(mode: Mode) -> Value {
    let mut message = meter::setup();
    message["setup"]["systemInstruction"] = json!({"parts":[{"text":"Kısa, doğal Türkçe cümlelerle yanıt ver. Yalnızca sesli sohbet ediyorsun. Ekranı göremezsin, uygulama açamazsın ve hiçbir işlem gerçekleştiremezsin."}]});
    if mode == Mode::Game {
        message["setup"]["inputAudioTranscription"] = json!({});
        message["setup"]["systemInstruction"] = json!({"parts":[{"text":"Bu bir sesli oyun. Her turda yalnızca tek, kısa bir Türkçe sözcükle yanıt ver. Sağ, sol veya başa komutunu duyunca Tamam de. Başka sözlere Tekrarla de. Bilgisayarı veya ekranı kontrol edemezsin."}]});
    }
    if !crate::language::turkish() {
        message["setup"]["systemInstruction"]["parts"][0]["text"] = json!(if mode == Mode::Game {
            "In this voice game, reply only OK to right, left or reset. Otherwise say Repeat. You cannot see or operate the computer."
        } else {
            "Reply briefly in natural English. You only have audio. You cannot see or operate the computer."
        });
    }
    message
}
pub(super) fn packet(pcm: audio::Samples) -> Message {
    let mut bytes = [0u8; audio::FRAME * 2];
    for (dest, sample) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(pcm) {
        dest.copy_from_slice(&sample.to_le_bytes());
    }
    Message::text(json!({"realtimeInput":{"audio":{"mimeType":"audio/pcm;rate=16000","data":STANDARD.encode(bytes)}}}).to_string())
}
pub(super) fn process(
    value: &Value,
    state: &Shared,
    tx: &mpsc::Sender<audio::Playback>,
) -> Result<()> {
    if state.stop.load(Ordering::Acquire) {
        return Err(DISCONNECTED);
    }
    if value.get("error").is_some() || value.get("toolCall").is_some() {
        return Err(INVALID);
    }
    if value.get("goAway").is_some() {
        return Err(DISCONNECTED);
    }
    let Some(content) = value.get("serverContent") else {
        return Ok(());
    };
    if let Some(game) = &state.game {
        game.lock().map_err(|_| INVALID)?.receive(content);
    }
    if content["interrupted"] == true {
        state.epoch.fetch_add(1, Ordering::AcqRel);
        state.speaking.store(false, Ordering::Release);
        return Ok(());
    }
    if let Some(parts) = content["modelTurn"]["parts"].as_array() {
        for part in parts {
            let Some(data) = part.get("inlineData") else {
                continue;
            };
            if !matches!(
                data["mimeType"].as_str(),
                Some("audio/pcm;rate=24000" | "audio/pcm")
            ) {
                return Err(INVALID);
            }
            let bytes = STANDARD
                .decode(data["data"].as_str().ok_or(INVALID)?)
                .map_err(|_| INVALID)?;
            if bytes.is_empty() || bytes.len() % 2 != 0 || bytes.len() > 96000 {
                return Err(INVALID);
            }
            let samples = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            tx.try_send((state.epoch.load(Ordering::Acquire), samples))
                .map_err(|_| "Ses kuyruğu doldu. Oturum durdu.")?;
            state.speaking.store(true, Ordering::Release);
        }
    }
    if content["turnComplete"] == true {
        state.replies.fetch_add(1, Ordering::Relaxed);
        state.speaking.store(false, Ordering::Release);
    }
    Ok(())
}
pub(super) fn decode(message: Message) -> Result<Option<Value>> {
    match message {
        Message::Text(_) | Message::Binary(_) => serde_json::from_slice(&message.into_data())
            .map(Some)
            .map_err(|_| INVALID),
        Message::Ping(_) | Message::Pong(_) => Ok(None),
        _ => Err(DISCONNECTED),
    }
}
pub(super) async fn connect(
    state: &Shared,
    mode: Mode,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
> {
    connect_with(state, setup(mode)).await
}
/// Open one Live session with a caller-built setup message.
pub(super) async fn connect_with(
    state: &Shared,
    setup: Value,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
> {
    let mut request = ENDPOINT.into_client_request().map_err(|_| INVALID)?;
    {
        let key = vault::read_voice_key()?;
        let mut header = tokio_tungstenite::tungstenite::http::HeaderValue::from_bytes(&key)
            .map_err(|_| "Anahtar biçimi geçersiz.")?;
        header.set_sensitive(true);
        request.headers_mut().insert("x-goog-api-key", header);
    }
    if state.stop.load(Ordering::Acquire) {
        return Err(DISCONNECTED);
    }
    let started = std::time::Instant::now();
    let socket = timeout(Duration::from_secs(15), async {
        let stream = tokio::net::TcpStream::connect(("generativelanguage.googleapis.com", 443))
            .await
            .map_err(|_| "Google bağlantısı kurulamadı.")?;
        let _ = stream.set_nodelay(true);
        let config = WebSocketConfig::default()
            .max_message_size(Some(512 * 1024))
            .max_frame_size(Some(512 * 1024));
        // Single TLS handshake to a fixed host. Never follow redirects with a key.
        let (mut socket, _) =
            tokio_tungstenite::client_async_tls_with_config(request, stream, Some(config), None)
                .await
                .map_err(|err| match err {
                    tokio_tungstenite::tungstenite::Error::Http(response) => {
                        match response.status().as_u16() {
                            401 => "Google anahtarı reddetti. AI Studio’da kontrol et.",
                            403 => "Projenin Gemini Live erişimini kontrol et.",
                            429 => "Google kota sınırı. Kullanımı kontrol et.",
                            _ => "Google bağlantıyı kabul etmedi.",
                        }
                    }
                    _ => "Güvenli bağlantı kurulamadı. Ağı kontrol et.",
                })?;
        socket
            .send(Message::text(setup.to_string()))
            .await
            .map_err(|_| DISCONNECTED)?;
        loop {
            let m = socket
                .next()
                .await
                .ok_or(DISCONNECTED)?
                .map_err(|_| DISCONNECTED)?;
            if let Some(value) = decode(m)? {
                if !value["setupComplete"].is_object() {
                    return Err(
                        "Gemini Live kurulamadı. Anahtar, kota veya model erişimini kontrol et.",
                    );
                }
                break;
            }
        }
        Ok(socket)
    })
    .await
    .map_err(|_| "Bağlantı zaman aşımına uğradı.")??;
    state
        .setup_ms
        .store(started.elapsed().as_millis() as usize, Ordering::Release);
    Ok(socket)
}
async fn run(state: &Arc<Shared>, mode: Mode) -> Result<()> {
    if mode != Mode::Check {
        request_permission().await?;
    }
    if state.stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut socket = connect(state, mode).await?;
    if mode == Mode::Check {
        return Ok(());
    }
    if state.stop.load(Ordering::Acquire) || microphone()? != AVAuthorizationStatus::Authorized {
        return Err("Mikrofon kapalı.");
    }
    let (input, mut mic) = mpsc::channel(16);
    let (speaker, output) = mpsc::channel(96);
    let _streams = audio::streams(state, input, output)?;
    state.ready.store(true, Ordering::Release);
    let mut check = tokio::time::interval(Duration::from_millis(250));
    loop {
        tokio::select! {
        _=check.tick()=>{
        if state.failed.load(Ordering::Acquire)||microphone()?!=AVAuthorizationStatus::Authorized{return Err("Mikrofon izni veya ses bağlantısı kesildi.")}
        }
        data=mic.recv()=>{
        if state.stop.load(Ordering::Acquire){return Ok(())}
        if state.failed.load(Ordering::Acquire) || microphone()? != AVAuthorizationStatus::Authorized {
            return Err("Ses akışı durdu. Mikrofon iznini ve ses aygıtını kontrol et.");
        }
        timeout(Duration::from_millis(300), socket.send(packet(data.ok_or(DISCONNECTED)?)))
            .await.map_err(|_|"Ses gönderimi zaman aşımına uğradı.")?.map_err(|_|DISCONNECTED)?;
        }
        result=socket.next()=>{
        if let Some(value)=decode(result.ok_or(DISCONNECTED)?.map_err(|_|DISCONNECTED)?)?{process(&value,state,&speaker)?;}
        }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_only() {
        let v = setup(Mode::Talk);
        assert_eq!(setup(Mode::Check), v);
        assert!(v["setup"].get("inputAudioTranscription").is_none());
        let game = setup(Mode::Game);
        assert!(game["setup"]["inputAudioTranscription"].is_object());
        assert!(game["setup"].get("tools").is_none());
        assert!(v["setup"].get("tools").is_none());
        assert!(v["setup"].get("realtimeInputConfig").is_none());
        let message = decode(packet([123; 320])).unwrap().unwrap();
        assert_eq!(
            STANDARD
                .decode(message["realtimeInput"]["audio"]["data"].as_str().unwrap())
                .unwrap()
                .len(),
            640
        );
    }
    #[test]
    fn interrupted_and_stopped() {
        let state = Shared::default();
        let (tx, mut rx) = mpsc::channel(1);
        let audio = json!({"serverContent":{"modelTurn":{"parts":[{"inlineData":{"mimeType":"audio/pcm;rate=24000","data":"AQACAA=="}}]}}});
        process(&audio, &state, &tx).unwrap();
        assert_eq!(rx.try_recv().unwrap(), (0, vec![1, 2]));
        process(&json!({"serverContent":{"interrupted":true}}), &state, &tx).unwrap();
        assert_eq!(state.epoch.load(Ordering::Acquire), 1);
        state.stop.store(true, Ordering::Release);
        assert!(process(&audio, &state, &tx).is_err());
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn two_turns_without_rearming() {
        let state = Shared::default();
        let (tx, mut rx) = mpsc::channel(1);
        for n in 1..=2 {
            let reply = json!({"serverContent":{"modelTurn":{"parts":[{"inlineData":{"mimeType":"audio/pcm","data":"AQACAA=="}}]}}});
            process(&reply, &state, &tx).unwrap();
            assert!(state.speaking.load(Ordering::Acquire));
            assert_eq!(rx.try_recv().unwrap().1, vec![1, 2]);
            process(&json!({"serverContent":{"turnComplete":true}}), &state, &tx).unwrap();
            assert!(!state.speaking.load(Ordering::Acquire));
            assert_eq!(state.replies.load(Ordering::Acquire), n);
            assert!(!state.stop.load(Ordering::Acquire));
        }
    }
    #[test]
    fn bad_messages() {
        let (tx, _rx) = mpsc::channel(1);
        for v in [
            json!({"toolCall":{}}),
            json!({"serverContent":{"modelTurn":{"parts":[{"inlineData":{"mimeType":"image/jpeg","data":"Aw=="}}]}}}),
        ] {
            assert!(process(&v, &Shared::default(), &tx).is_err());
        }
    }
}
