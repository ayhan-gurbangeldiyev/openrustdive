use super::*;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_avf_audio::{AVAudioEngine, AVAudioPCMBuffer, AVAudioTime};
use objc2_speech::*;
use std::ptr::NonNull;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
pub(super) fn permissions() -> String {
    fn name(granted: bool, pending: bool) -> &'static str {
        if granted {
            "açık"
        } else if pending {
            "sorulmadı"
        } else {
            "kapalı"
        }
    }
    unsafe {
        let sp = SFSpeechRecognizer::authorizationStatus();
        let mic = AVMediaTypeAudio.map(|a| AVCaptureDevice::authorizationStatusForMediaType(a));
        format!(
            "Konuşma: {}    Mikrofon: {}",
            name(sp == Auth::Authorized, sp == Auth::NotDetermined),
            name(
                mic == Some(AVAuthorizationStatus::Authorized),
                mic == Some(AVAuthorizationStatus::NotDetermined)
            )
        )
    }
}

pub(super) struct Listener {
    engine: Retained<AVAudioEngine>,
    task: Retained<SFSpeechRecognitionTask>,
    _recognizer: Retained<SFSpeechRecognizer>,
    rx: mpsc::Receiver<Option<String>>,
    pending: Option<(Instant, String)>,
    last: String,
    signal: Arc<AtomicU8>,
}
impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: a single owner installs and removes one tap per engine.
        unsafe {
            self.engine.stop();
            self.engine.inputNode().removeTapOnBus(0);
            self.task.cancel();
        }
    }
}
type Auth = SFSpeechRecognizerAuthorizationStatus;
pub(super) fn authorize() -> mpsc::Receiver<bool> {
    let (tx, rx) = mpsc::channel();
    // SAFETY: framework copies blocks. No microphone stream before both grants.
    unsafe {
        let callback = RcBlock::new(move |status: Auth| {
            let Some(audio) = AVMediaTypeAudio.filter(|_| status == Auth::Authorized) else {
                let _ = tx.send(false);
                return;
            };
            let out = tx.clone();
            let done = RcBlock::new(move |ok: objc2::runtime::Bool| {
                let _ = out.send(ok.as_bool());
            });
            AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &done);
        });
        SFSpeechRecognizer::requestAuthorization(&callback);
    }
    rx
}
impl Listener {
    pub(super) fn start() -> Result<Self, &'static str> {
        let r = recognizer().ok_or("Türkçe tanıma bulunamadı.")?;
        // SAFETY: fail closed before installing a tap. The PCM callback owns
        // the request. It does not retain a buffer or access any UI state.
        unsafe {
            if SFSpeechRecognizer::authorizationStatus() != Auth::Authorized
                || AVMediaTypeAudio.is_none_or(|a| {
                    AVCaptureDevice::authorizationStatusForMediaType(a)
                        != AVAuthorizationStatus::Authorized
                })
            {
                return Err("Mikrofon veya konuşma tanıma izni eksik.");
            }
            if !r.supportsOnDeviceRecognition() || !r.isAvailable() {
                return Err("Yerel Türkçe tanıma hazır değil.");
            }
            let req = SFSpeechAudioBufferRecognitionRequest::new();
            req.setRequiresOnDeviceRecognition(true);
            req.setShouldReportPartialResults(true);
            let engine = AVAudioEngine::new();
            let node = engine.inputNode();
            let fmt = node.outputFormatForBus(0);
            if fmt.channelCount() == 0 || fmt.sampleRate() <= 0. {
                return Err("Mikrofon bulunamadı.");
            }
            let (tx, rx) = mpsc::sync_channel(8);
            let result = RcBlock::new(
                move |raw: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                    if let Some(v) = raw.as_ref() {
                        let text = v.bestTranscription().formattedString().to_string();
                        let _ = tx.try_send(Some(text));
                        if v.isFinal() {
                            let _ = tx.try_send(None);
                        }
                    } else if !error.is_null() {
                        let _ = tx.try_send(None);
                    }
                },
            );
            let task = r.recognitionTaskWithRequest_resultHandler(&req, &result);
            let signal = Arc::new(AtomicU8::new(0));
            let level = signal.clone();
            let callback = RcBlock::new(
                move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
                    let pcm = buffer.as_ref();
                    // Only retain a coarse activity flag. First float channel is valid for frameLength samples.
                    let active = pcm.floatChannelData().as_ref().is_some_and(|p| {
                        std::slice::from_raw_parts(p.as_ptr(), pcm.frameLength() as usize)
                            .iter()
                            .any(|v| v.abs() > 0.008)
                    });
                    level.fetch_max(if active { 2 } else { 1 }, Ordering::Relaxed);
                    req.appendAudioPCMBuffer(pcm);
                },
            );
            node.installTapOnBus_bufferSize_format_block(0, 1024, None, RcBlock::as_ptr(&callback));
            let state = Self {
                engine,
                task,
                _recognizer: r,
                rx,
                pending: None,
                last: String::new(),
                signal,
            };
            state
                .engine
                .startAndReturnError()
                .map_err(|_| "Mikrofon başlatılamadı.")?;
            Ok(state)
        }
    }
    pub(super) fn state(&self) -> &'static str {
        if !self.last.is_empty() {
            return "Konuşma algılandı";
        }
        match self.signal.load(Ordering::Relaxed) {
            0 => "Ses tamponu bekleniyor",
            1 => "Ses düşük",
            _ => "Ses var · konuşma bekleniyor",
        }
    }
    pub(super) fn poll(&mut self) -> Result<Option<String>, ()> {
        loop {
            match self.rx.try_recv() {
                Ok(Some(s)) if s != self.last => {
                    self.last = s.clone();
                    self.pending = Some((Instant::now(), s));
                }
                Ok(Some(_)) => (),
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    return self.pending.take().map(|(_, s)| Some(s)).ok_or(());
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(t, _)| t.elapsed() >= Duration::from_millis(540))
        {
            return Ok(self.pending.take().map(|(_, s)| s));
        }
        Ok(None)
    }
}
