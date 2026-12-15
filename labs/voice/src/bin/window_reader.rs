//! Standalone local-only reader. Never enumerate the desktop or read saved keys.
#[path = "reader/guide.rs"]
mod guide;
#[path = "reader/listen.rs"]
mod listen;
#[path = "reader/overlay.rs"]
mod overlay;
use block2::RcBlock;
use objc2::DefinedClass;
use objc2::{
    AnyThread, ClassType, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_avf_audio::{
    AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesizer, AVSpeechUtterance,
};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::{
    NSArray, NSDictionary, NSError, NSObject, NSObjectNSDelayedPerforming,
    NSObjectNSThreadPerformAdditions, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use objc2_screen_capture_kit::*;
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest};
use std::{
    cell::RefCell,
    sync::mpsc,
    time::{Duration, Instant},
};

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}
const LIMIT: Duration = Duration::from_secs(90);
const TTL: Duration = Duration::from_secs(4);

fn safe_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    (3..=100).contains(&line.chars().count())
        && !line
            .chars()
            .any(|c| c.is_control() || "@•*:/=<>[]".contains(c))
        && line.chars().filter(|c| c.is_numeric()).count() < 4
        && line.split_whitespace().all(|w| w.chars().count() < 24)
        && ![
            "password",
            "şifre",
            "parola",
            "passcode",
            "anahtar",
            "token",
            "secret",
            "api key",
            "verification",
            "doğrulama",
            "kredi kart",
            "private key",
            "aq.",
            "aiza",
            "sk-",
        ]
        .iter()
        .any(|x| lower.contains(x))
}

fn recognize(handler: &VNImageRequestHandler) -> Result<(Vec<String>, guide::Hits), isize> {
    let request = VNRecognizeTextRequest::new();
    request.setMinimumTextHeight(0.006);
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&[ns("tr-TR"), ns("en-US")]));
    let requests = NSArray::<VNRequest>::from_slice(&[&request]);
    handler
        .performRequests_error(&requests)
        .map_err(|e| e.code())?;
    let results = request.results().ok_or(-1isize)?;
    let mut lines = Vec::new();
    let mut hits = Vec::new();
    for i in 0..results.count().min(128) {
        let Some(word) = results.objectAtIndex(i).topCandidates(1).firstObject() else {
            continue;
        };
        if word.confidence() < 0.65 {
            continue;
        }
        let raw = word.string().to_string();
        let line = raw.trim();
        if !safe_line(line) {
            continue;
        }
        if results.count() <= 128 {
            hits.push((line.to_owned(), unsafe {
                results.objectAtIndex(i).boundingBox()
            }));
        }
        if lines.len() < 10 && !lines.iter().any(|s| s == line) {
            lines.push(line.to_owned());
        }
    }
    Ok((lines, hits))
}

fn local_command(input: &str, lines: &[String]) -> String {
    let input = input.trim();
    if let Some(text) = input.strip_prefix("yaz ").filter(|t| safe_line(t)) {
        return text.to_owned();
    }
    if input == "oku" {
        return describe(&[], lines).unwrap_or_else(|| "Okunabilir metin yok.".into());
    }
    if let Some(query) = input.strip_prefix("bul ").filter(|q| !q.trim().is_empty()) {
        let key = query.to_lowercase();
        return lines
            .iter()
            .find(|line| line.to_lowercase().contains(&key))
            .cloned()
            .unwrap_or_else(|| "Okunan satırlarda bulunamadı.".into());
    }
    "Komutlar · yaz Merhaba / bul kelime / oku".into()
}
#[test]
fn local_only() {
    let lines = vec!["Bugün güneşli".to_owned()];
    assert_eq!(local_command("bul güneş", &lines), lines[0]);
    assert_eq!(local_command("oku", &lines), lines[0]);
    assert_eq!(local_command("yaz Merhaba", &[]), "Merhaba");
    assert!(!local_command("yaz 123456", &[]).contains("123456"));
}
fn describe(old: &[String], new: &[String]) -> Option<String> {
    let mut fresh = new.iter().filter(|line| !old.contains(line));
    let mut phrase = fresh.next()?.clone();
    for line in fresh.take(2) {
        if phrase.chars().count() + line.chars().count() > 145 {
            break;
        }
        phrase.push_str(". ");
        phrase.push_str(line);
    }
    Some(phrase)
}

fn best_voice() -> Retained<AVSpeechSynthesisVoice> {
    // SAFETY: query installed system voices only, on the main thread.
    unsafe {
        let voices = AVSpeechSynthesisVoice::speechVoices();
        let mut best = AVSpeechSynthesisVoice::voiceWithLanguage(Some(&ns("tr-TR")))
            .expect("Install a Turkish system voice");
        for i in 0..voices.count() {
            let v = voices.objectAtIndex(i);
            if v.language().to_string() == "tr-TR" && v.quality().0 > best.quality().0 {
                best = v;
            }
        }
        best
    }
}
type Frame = (Instant, Result<(Vec<String>, guide::Hits), isize>);
struct SinkState {
    frames: mpsc::SyncSender<Frame>,
    errors: mpsc::Sender<isize>,
}
define_class!(
    // SAFETY: only thread-safe senders are shared with ScreenCaptureKit.
    #[unsafe(super=NSObject)]
    #[ivars=SinkState]
    struct Sink;
    unsafe impl NSObjectProtocol for Sink {}
    unsafe impl SCStreamDelegate for Sink {
        #[unsafe(method(stream:didStopWithError:))]
        #[allow(non_snake_case)]
        unsafe fn stream_didStopWithError(&self, _: &SCStream, error: &NSError) {
            let _ = self.ivars().errors.send(error.code());
        }
    }
    unsafe impl SCStreamOutput for Sink {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        #[allow(non_snake_case)]
        unsafe fn stream_didOutputSampleBuffer_ofType(
            &self,
            _: &SCStream,
            sample: &CMSampleBuffer,
            kind: SCStreamOutputType,
        ) {
            // SAFETY: framework-owned buffer is borrowed synchronously only.
            if kind != SCStreamOutputType::Screen {
                return;
            }
            let Some(buffer) = (unsafe { sample.image_buffer() }) else {
                return;
            };
            let now = Instant::now();
            let result = autoreleasepool(|_| {
                let handler = unsafe {
                    VNImageRequestHandler::initWithCVPixelBuffer_options(
                        VNImageRequestHandler::alloc(),
                        &buffer,
                        &NSDictionary::new(),
                    )
                };
                recognize(&handler)
            });
            let _ = self.ivars().frames.try_send((now, result));
        }
    }
);
struct Feed {
    stream: Retained<SCStream>,
    _sink: Retained<Sink>,
    frames: mpsc::Receiver<Frame>,
    errors: mpsc::Receiver<isize>,
}
impl Drop for Feed {
    fn drop(&mut self) {
        // SAFETY: callbacks only hold senders to this session's private channels.
        unsafe { self.stream.stopCaptureWithCompletionHandler(None) }
    }
}
fn dimensions(size: NSSize, fallback: Option<NSSize>) -> (usize, usize) {
    let valid = |s: &NSSize| {
        s.width.is_finite() && s.height.is_finite() && s.width >= 16. && s.height >= 16.
    };
    let Some(s) = Some(size).filter(valid).or_else(|| fallback.filter(valid)) else {
        return (1600, 1000);
    };
    let k = (1920. / s.width).min(1440. / s.height).min(2.);
    (
        (s.width * k).round().max(16.) as usize,
        (s.height * k).round().max(16.) as usize,
    )
}
#[test]
fn missing_geometry() {
    let empty = NSSize::new(0., 0.);
    assert_eq!(
        dimensions(empty, Some(NSSize::new(800., 600.))),
        (1600, 1200)
    );
    assert_eq!(dimensions(empty, None), (1600, 1000));
    assert_eq!(
        dimensions(NSSize::new(f64::NAN, 0.), Some(empty)),
        (1600, 1000)
    );
}
fn start(filter: &SCContentFilter) -> Result<Feed, isize> {
    let (tx, frames) = mpsc::sync_channel(2);
    let (err, errors) = mpsc::channel();
    let err_copy = err.clone();
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: callback error is valid until this block returns.
        if let Some(e) = unsafe { error.as_ref() } {
            let _ = err.send(e.code());
        }
    });
    // SAFETY: single-window picker filter or same-process fixture. Retain
    // delegate and stream together. Screen is the only registered output.
    unsafe {
        let state = SinkState {
            frames: tx,
            errors: err_copy,
        };
        let sink: Retained<Sink> = msg_send![super(Sink::alloc().set_ivars(state)), init];
        let cfg = SCStreamConfiguration::new();
        // A new filter can report CGRectZero before the first frame.
        // Never translate missing geometry into a 2x2 output texture.
        let size = filter.contentRect().size;
        let fallback = filter
            .includedWindows()
            .firstObject()
            .map(|w| w.frame().size);
        let (width, height) = dimensions(size, fallback);
        cfg.setWidth(width);
        cfg.setHeight(height);
        cfg.setScalesToFit(true);
        cfg.setPreservesAspectRatio(true);
        cfg.setShowsCursor(false);
        // Explicit SDR BGRA avoids Vision InvalidImage on native stream buffers.
        cfg.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
        cfg.setCapturesAudio(false);
        cfg.setCaptureMicrophone(false);
        cfg.setMinimumFrameInterval(CMTime::new(1, 5));
        cfg.setQueueDepth(3);
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            filter,
            &cfg,
            Some(ProtocolObject::from_ref(&*sink)),
        );
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(&*sink),
                SCStreamOutputType::Screen,
                None,
            )
            .map_err(|e| e.code())?;
        stream.startCaptureWithCompletionHandler(Some(&done));
        Ok(Feed {
            stream,
            _sink: sink,
            frames,
            errors,
        })
    }
}
fn target(filter: &SCContentFilter, fixture: Option<u32>) -> Option<(u32, i32)> {
    // SAFETY: only the picker result is inspected on macOS 15.2+.
    unsafe {
        if filter.style() != SCShareableContentStyle::Window {
            return None;
        }
        let list = filter.includedWindows();
        if list.count() != 1 {
            return None;
        }
        let win = list.firstObject()?;
        let pid = win.owningApplication()?.processID();
        let id = win.windowID();
        if id == 0 || pid <= 0 || (pid == std::process::id() as i32 && fixture != Some(id)) {
            return None;
        }
        Some((id, pid))
    }
}
struct Reading {
    filter: Retained<SCContentFilter>,
    identity: (u32, i32),
    started: Instant,
    feed: Feed,
    received: bool,
    old: Vec<String>,
    hits: guide::Hits,
}
struct Ui {
    window: Retained<NSWindow>,
    overlay: overlay::Overlay,
    input: Retained<NSTextField>,
    tray: Retained<NSStatusItem>,
    sound: bool,
    pointer: guide::Pointer,
    diagnostic: Option<Retained<NSTextField>>,
    fixture: Option<Retained<NSWindow>>,
    reason: String,
    auth: Option<mpsc::Receiver<bool>>,
    listener: Option<listen::Listener>,
    handsfree: bool,
    resume: Instant,

    synth: Retained<AVSpeechSynthesizer>,
    voice: Retained<AVSpeechSynthesisVoice>,
    probe: bool,
    selecting: bool,
    reading: Option<Reading>,
    next_phrase: Option<String>,
}
thread_local! {static UI:RefCell<Option<Ui>>=const{RefCell::new(None)};}
fn with_ui(f: impl FnOnce(&mut Ui)) {
    UI.with(|slot| {
        if let Some(ui) = slot.borrow_mut().as_mut() {
            f(ui)
        }
    })
}
impl Ui {
    fn fixture_id(&self) -> Option<u32> {
        self.fixture.as_ref().map(|w| w.windowNumber() as u32)
    }

    fn mute(&mut self) {
        self.auth = None;
        self.listener = None;
        self.handsfree = false;
        self.badge();
    }
    fn respond(&mut self, input: &str) {
        self.pointer.hide();
        let mut result = if let Some(r) = &self.reading {
            if r.started.elapsed() >= LIMIT
                || target(&r.filter, self.fixture_id()) != Some(r.identity)
            {
                self.stop("Paylaşım sona erdi.");
                return;
            }
            let (line, hit) = guide::answer(input, &r.old, &r.hits);
            if let Some(b) = hit {
                let Some(size) = (unsafe {
                    r.filter
                        .includedWindows()
                        .firstObject()
                        .map(|w| w.frame().size)
                }) else {
                    self.stop("Pencere kayboldu.");
                    return;
                };
                if self.pointer.show(r.identity, b, size) {
                    format!("Okun gösterdiği yazı: {line}")
                } else {
                    "Konum doğrulanamadı. Pencereyi yeniden seç.".into()
                }
            } else {
                line
            }
        } else {
            local_command(input, &[])
        };
        if result.chars().count() > 145 {
            result = result.chars().take(145).collect();
        }
        self.overlay.show(&result);
        if self.sound && self.reading.is_some() {
            self.listener = None;
            self.resume = Instant::now() + Duration::from_millis(400);
            self.next_phrase = Some(result);
        }
    }
    fn voice_tick(&mut self) {
        if let Some(auth) = &self.auth {
            match auth.try_recv() {
                Ok(true) => {
                    self.auth = None;
                    self.handsfree = true;
                    self.overlay
                        .show("Dinliyorum · Ekranda ne var? / Kaydet nerede?");
                    self.next_phrase = None;
                    self.badge();
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => {
                    self.mute();
                    self.overlay.show("Mikrofon veya konuşma izni verilmedi.");
                    return;
                }
            }
        }
        if !self.handsfree {
            return;
        }
        if self.listener.is_none()
            && self.next_phrase.is_none()
            && Instant::now() >= self.resume
            && !unsafe { self.synth.isSpeaking() }
        {
            match listen::Listener::start() {
                Ok(l) => {
                    self.listener = Some(l);
                }
                Err(e) => {
                    self.mute();
                    self.overlay.show(e);
                    return;
                }
            }
        }
        if let Some(l) = &mut self.listener {
            match l.poll() {
                Ok(Some(q)) => {
                    self.listener = None;
                    self.resume = Instant::now() + Duration::from_millis(150);
                    if q.to_lowercase().trim_end_matches('.') == "durdur" {
                        self.stop("Durduruldu.");
                        return;
                    }
                    self.respond(&q);
                    self.resume = Instant::now() + Duration::from_millis(500);
                }
                Ok(None) => (),
                Err(()) => {
                    self.mute();
                    self.overlay
                        .show("Yerel dinleme sona erdi. Menüden tekrar açabilirsin.");
                }
            }
        }
    }

    fn speak(&self, phrase: &str) {
        // SAFETY: plain local speech on the main thread. Never modify device volume.
        unsafe {
            let text = AVSpeechUtterance::speechUtteranceWithString(&ns(phrase));
            text.setVoice(Some(&self.voice));
            text.setVolume(1.0);
            text.setRate(0.55);
            self.synth.speakUtterance(&text);
        }
    }

    fn badge(&self) {
        if let Some(button) = self.tray.button(self.window.mtm()) {
            button.setTitle(&ns(if self.handsfree {
                "● Mikrofon"
            } else if self.reading.is_some() {
                "● Durdur"
            } else {
                "Dive"
            }));
        }
    }
    fn stop(&mut self, reason: &str) {
        self.reason = reason.to_string();
        self.mute();
        self.pointer.hide();
        self.reading = None;
        if let Some(w) = self.fixture.take() {
            w.orderOut(None);
        }
        self.selecting = false;
        self.next_phrase = None;
        // SAFETY: main-thread owned synthesizer.
        unsafe {
            self.synth
                .stopSpeakingAtBoundary(AVSpeechBoundary::Immediate);
        }
        if self.probe || self.diagnostic.is_some() {
            eprintln!("stop {reason}");
        }
        self.overlay.hide();
        self.badge();
        self.overlay.show(reason);
    }
    fn tick(&mut self) {
        if let Some(label) = &self.diagnostic {
            let stage = if let Some(l) = &self.listener {
                l.state()
            } else if self.auth.is_some() {
                "İzin bekleniyor"
            } else if self.handsfree {
                "Yanıt"
            } else if self.reading.is_some() {
                "Pencere açık"
            } else {
                self.reason.as_str()
            };
            let text = ns(&format!("{}   ·   {}", listen::permissions(), stage));
            if label.stringValue() != text {
                label.setStringValue(&text);
            }
        }
        self.overlay.tick();
        self.pointer.tick();
        let fixture = self.fixture_id();
        let Some(read) = self.reading.as_mut() else {
            return;
        };
        if read.started.elapsed() >= LIMIT || target(&read.filter, fixture) != Some(read.identity) {
            self.stop("Okuma durdu. Yeniden bir pencere seçebilirsin.");
            return;
        }

        if let Ok(code) = read.feed.errors.try_recv() {
            self.stop(&format!("Pencere akışı durdu ({code}). Tekrar seç."));
            return;
        }
        if !read.received && read.started.elapsed() > Duration::from_secs(8) {
            self.stop("Pencereden ilk görüntü gelmedi. Tekrar seç.");
            return;
        }
        while let Ok((since, result)) = read.feed.frames.try_recv() {
            if since.elapsed() > TTL {
                self.stop("Metin tanıma çok uzun sürdü.");
                return;
            }
            let (lines, hits) = match result {
                Ok(data) => data,
                Err(code) => {
                    self.stop(&format!("Metin tanıma hatası ({code})."));
                    return;
                }
            };
            if hits != read.hits {
                self.pointer.hide();
                read.hits = hits;
            }
            if self.probe && (!read.received || lines != read.old) {
                eprintln!(
                    "frame_ms={} ocr_ms={} readable={} fixture_match={}",
                    read.started.elapsed().as_millis(),
                    since.elapsed().as_millis(),
                    !lines.is_empty(),
                    lines.iter().any(|l| l == "Bugün hava güneşli")
                );
            }
            if !read.received && lines.is_empty() {
                self.overlay
                    .show("Görüntü alındı · Okunabilir metin bekleniyor");
            }
            read.received = true;
            if lines != read.old && !self.handsfree {
                self.next_phrase = if self.probe {
                    lines
                        .iter()
                        .find(|l| l.as_str() == "Bugün hava güneşli" && !read.old.contains(l))
                        .cloned()
                } else {
                    describe(&read.old, &lines)
                };
                if let Some(phrase) = self.next_phrase.as_deref() {
                    self.overlay.show(phrase);
                }
                if !self.sound {
                    self.next_phrase = None;
                }
            }
            read.old = lines;
        }
        self.voice_tick();
        // SAFETY: all speech is plain text, on the main thread. No SSML,
        // argument interpolation, network connection or OS commands.
        unsafe {
            if !self.synth.isSpeaking()
                && let Some(phrase) = self.next_phrase.take()
            {
                if self.probe {
                    eprintln!("speech queued");
                }
                self.speak(&phrase);
            }
        }
    }
}
define_class!(
    // SAFETY: stateless NSObject. Picker callbacks only enqueue a selector
    // on the main thread. UI access is confined to that thread.
    #[unsafe(super=NSObject)]
    struct Reader;
    unsafe impl NSObjectProtocol for Reader {}
    unsafe impl SCContentSharingPickerObserver for Reader {
        #[unsafe(method(contentSharingPicker:didCancelForStream:))]
        #[allow(non_snake_case)]
        unsafe fn contentSharingPicker_didCancelForStream(&self,_:&SCContentSharingPicker,_:Option<&SCStream>){self.deliver(None)}
        #[unsafe(method(contentSharingPicker:didUpdateWithFilter:forStream:))]
        #[allow(non_snake_case)]
        unsafe fn contentSharingPicker_didUpdateWithFilter_forStream(&self,_:&SCContentSharingPicker,filter:&SCContentFilter,_:Option<&SCStream>){self.deliver(Some(filter))}
        #[unsafe(method(contentSharingPickerStartDidFailWithError:))]
        #[allow(non_snake_case)]
        unsafe fn contentSharingPickerStartDidFailWithError(&self,_:&NSError){self.deliver(None)}
    }
    impl Reader {
        #[unsafe(method(fixtureFilter:))]
        fn fixture_filter(&self,filter:&SCContentFilter){
            TEST_FILTER.with(|slot|*slot.borrow_mut()=Some(filter.retain()));
        }
        #[unsafe(method(selected:))]
        fn selected(&self,filter:Option<&SCContentFilter>){
            with_ui(|ui|{
                if !ui.selecting {ui.stop("Paylaşım durdu.");return}
                if ui.probe {eprintln!("selected");} ui.selecting=false;
                let Some((filter,id))=filter.and_then(|f|target(f,ui.fixture_id()).map(|id|(f,id))) else {ui.stop("Tek bir farklı uygulama penceresi seç.");return};
                let feed=match start(filter){Ok(v)=>v,Err(code)=>{ui.stop(&format!("Akış başlatılamadı ({code})."));return}};ui.reading=Some(Reading{filter:filter.retain(),identity:id,started:Instant::now(),feed,received:false,old:Vec::new(),hits:Vec::new()});
                if ui.diagnostic.is_none(){ui.window.orderOut(None);}
                ui.badge();
                ui.overlay.show("Tek pencere · 90 saniye · Dive menüsünden durdur");
            });
        }
        #[unsafe(method(diagnosticAction:))]
        fn diagnostic_action(&self,b:&NSButton){
            let item=NSMenuItem::new(MainThreadMarker::new().unwrap());
            item.setTag(b.tag());self.command(sel!(command:),&item);
            if b.tag()==3{b.setTitle(&item.title());}
        }
        #[unsafe(method(command:))]
        fn command(&self,item:&NSMenuItem){
            let m=MainThreadMarker::new().unwrap();
            match item.tag(){
                1=>self.toggle(sel!(toggle)),
                2=>with_ui(|ui|{
                    ui.window.makeKeyAndOrderFront(None);
                    NSApplication::sharedApplication(m).activate();
                    ui.window.makeFirstResponder(Some(&ui.input));
                }),
                3=>with_ui(|ui|{
                    ui.sound = !ui.sound;
                    item.setTitle(&ns(if ui.sound {"Sesi kapat"}else{"Sesi aç"}));
                    if !ui.sound {
                        ui.next_phrase=None;
                        unsafe{ui.synth.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate);}
                    }
                    ui.overlay.show(if ui.sound{"Yazı ve Türkçe ses"}else{"Yalnızca yazı"});
                }),
                4=>with_ui(|ui|ui.stop("Paylaşım kapalı")),
                5=>with_ui(|ui|{ui.overlay.hide();ui.pointer.hide();}),
                6=>with_ui(|ui|{
                    if ui.reading.is_none(){ui.overlay.show("Önce bir pencere seç.");return}
                    if ui.handsfree || ui.auth.is_some(){ui.mute();ui.overlay.show("Mikrofon kapalı");return}
                    ui.auth=Some(listen::authorize());
                    ui.overlay.show("Yalnızca bu Mac’te Türkçe dinleme · Durdur ile bitir");
                }),
                _=>{}
            }
        }
        #[unsafe(method(submit:))]
        fn submit(&self,_:&AnyObject){
            with_ui(|ui|{
                let input=ui.input.stringValue().to_string();
                ui.input.setStringValue(&ns(""));
                if ui.diagnostic.is_none(){ui.window.orderOut(None);}
                ui.respond(&input);
            });
        }
        #[unsafe(method(toggle))]
        fn toggle(&self){
            let mut present=false;
            with_ui(|ui|{
                if ui.reading.is_some()||ui.selecting{ui.stop("Okuma kapalı.");return}
                if ui.probe {eprintln!("picker");}
                if ui.diagnostic.is_none(){ui.window.orderOut(None);}ui.selecting=true;
                present=true;
            });
            // SAFETY: the singleton is configured once for single windows.
            if present {unsafe{SCContentSharingPicker::sharedPicker().present();}}
        }
        #[unsafe(method(tick:))]
        fn tick(&self,_:Option<&AnyObject>){
            let mut active=false;
            with_ui(|ui|{ui.tick();active=ui.reading.is_some();});
            // SAFETY: tick: is this one-argument selector on the main loop.
            unsafe{self.performSelector_withObject_afterDelay(sel!(tick:),None,if active{0.04}else{0.2});}
        }
    }
);
impl Reader {
    fn deliver(&self, f: Option<&SCContentFilter>) {
        // SAFETY: Foundation retains the picker argument until selected: runs.
        unsafe {
            self.performSelectorOnMainThread_withObject_waitUntilDone(
                sel!(selected:),
                f.map(|v| &**v as &AnyObject),
                false,
            );
        }
    }
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
fn main() {
    if !objc2::available!(macos = 15.2) {
        eprintln!("macOS 15.2+ required");
        return;
    }
    let m = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(m);
    if std::env::args().any(|a| a == "--voice-support") {
        let r = recognizer();
        println!(
            "tr-local={}",
            r.is_some_and(|r| unsafe { r.supportsOnDeviceRecognition() })
        );
        return;
    }
    if std::env::args().any(|a| a == "--verify-ocr") {
        autoreleasepool(|_| verify_ocr(m, &app));
        return;
    }
    let reader = autoreleasepool(|_| {
        let diagnostics = std::env::args().any(|a| a == "--diagnostics");
        app.setActivationPolicy(if diagnostics {
            NSApplicationActivationPolicy::Regular
        } else {
            NSApplicationActivationPolicy::Accessory
        });
        // SAFETY: no ivars, inherited NSObject initializer. Disable release
        // on close because Rust retains the window for the session.
        let reader: Retained<Reader> = unsafe { msg_send![Reader::class(), new] };
        let win = unsafe {
            let w = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(m),
                rect(0., 0., 492., if diagnostics { 212. } else { 116. }),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            );
            w.setReleasedWhenClosed(false);
            w
        };
        win.setTitle(&ns("OpenRustDive · Yerel pencere anlatımı"));

        win.center();
        win.setLevel(NSFloatingWindowLevel);
        let root = win.contentView().unwrap();
        let label = |text: &str, y: f64, size: f64| {
            let v = NSTextField::labelWithString(&ns(text), m);
            v.setFont(Some(&NSFont::systemFontOfSize(size)));
            v.setFrame(rect(22., y, 450., 26.));
            root.addSubview(&v);
            v
        };
        label(
            "Yerel komutlar  ·  yaz Merhaba   /   bul kelime   /   oku",
            72.,
            14.,
        );
        let input = NSTextField::new(m);
        input.setFrame(rect(20., 25., 343., 32.));
        root.addSubview(&input);
        // SAFETY: the reader remains alive for all menu and field actions.
        let button = unsafe {
            input.setTarget(Some(&reader));
            input.setAction(Some(sel!(submit:)));
            NSButton::buttonWithTitle_target_action(
                &ns("Göster"),
                Some(&reader),
                Some(sel!(submit:)),
                m,
            )
        };
        button.setFrame(rect(370., 21., 102., 40.));
        root.addSubview(&button);
        let diagnostic = diagnostics.then(|| {
            let state = label("İzinler okunuyor", 170., 12.);
            for (i, (name, tag)) in [
                ("Pencere seç", 1),
                ("Mikrofon", 6),
                ("Sesi aç", 3),
                ("Durdur", 4),
            ]
            .into_iter()
            .enumerate()
            {
                let b = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &ns(name),
                        Some(&reader),
                        Some(sel!(diagnosticAction:)),
                        m,
                    )
                };
                b.setTag(tag);
                b.setFrame(rect(14. + i as f64 * 116., 116., 116., 38.));
                root.addSubview(&b);
            }
            state
        });
        let tray = NSStatusBar::systemStatusBar().statusItemWithLength(-1.);
        let menu = NSMenu::new(m);
        for (name, tag) in [
            ("Durdur", 4),
            ("Pencere seç · 90 sn", 1),
            ("Mikrofonu aç / kapat · Yerel Türkçe", 6),
            ("Yazılı komut…", 2),
            ("Sesi aç", 3),
            ("Yazıyı gizle", 5),
        ] {
            unsafe {
                let item = menu.addItemWithTitle_action_keyEquivalent(
                    &ns(name),
                    Some(sel!(command:)),
                    &ns(""),
                );
                item.setTag(tag);
                item.setTarget(Some(&reader));
            }
        }
        unsafe {
            menu.addItemWithTitle_action_keyEquivalent(&ns("Çık"), Some(sel!(terminate:)), &ns(""));
        }
        tray.setMenu(Some(&menu));
        // SAFETY: supported macOS version checked above. App retains reader
        // for the lifetime of the picker. Only a single window may be chosen.
        unsafe {
            let picker = SCContentSharingPicker::sharedPicker();
            let config = SCContentSharingPickerConfiguration::new();
            config.setAllowedPickerModes(SCContentSharingPickerMode::SingleWindow);
            config.setAllowsChangingSelectedContent(false);
            picker.setDefaultConfiguration(&config);
            picker.addObserver(ProtocolObject::from_ref(&*reader));
            picker.setActive(true);
            let voice = best_voice();
            UI.with(|u| {
                *u.borrow_mut() = Some(Ui {
                    window: win.clone(),
                    pointer: guide::Pointer::new(m),
                    diagnostic,
                    fixture: None,
                    reason: "Kapalı".into(),
                    auth: None,
                    listener: None,
                    handsfree: false,
                    resume: Instant::now(),
                    input,
                    tray,
                    overlay: overlay::Overlay::new(m),
                    sound: std::env::args().any(|a| a == "--textedit-test"),

                    synth: AVSpeechSynthesizer::new(),
                    voice,
                    probe: std::env::args().any(|a| a == "--textedit-test"),
                    selecting: false,
                    reading: None,
                    next_phrase: None,
                })
            });
        }
        app.finishLaunching();
        if diagnostics {
            win.makeKeyAndOrderFront(None);
            app.activate();
        }
        with_ui(|ui| {
            ui.badge();
            ui.overlay
                .show("OpenRustDive hazır. Menü çubuğunda Dive → Yazılı komut…");
        });
        if diagnostics && std::env::args().any(|a| a == "--self-guide") {
            let (fixture, label) = make_fixture(m);
            label.setStringValue(&ns("Kaydet"));
            fixture.display();
            let filter = fixture_filter(&fixture);
            with_ui(|ui| {
                ui.fixture = Some(fixture);
                ui.selecting = true;
            });
            unsafe {
                let _: () = msg_send![&*reader,selected:&*filter];
            }
            win.makeKeyAndOrderFront(None);
        }
        if std::env::args().any(|a| a == "--verify-overlay") {
            with_ui(|ui| {
                ui.overlay.check();
                assert!(!ui.window.isVisible());
                ui.input.setStringValue(&ns("yaz Merhaba"));
            });
            unsafe {
                let _: () = msg_send![&*reader,submit:&*reader];
            }
            with_ui(|ui| {
                ui.overlay.check();
                assert!(ui.input.stringValue().to_string().is_empty());
                ui.selecting = true;
                ui.stop("Paylaşım kapalı");
                assert!(!ui.selecting && ui.reading.is_none() && ui.next_phrase.is_none());
                ui.overlay.hide();
            });
            println!("overlay: visible, non-key, click-through; command window hidden");
            std::process::exit(0);
        }
        // SAFETY: tick: accepts nil and schedules only one follow-up.
        unsafe {
            reader.performSelector_withObject_afterDelay(sel!(tick:), None, 0.04);
        }
        reader
    });
    app.run();
    drop(reader);
}
#[test]
fn changed_text_only() {
    let items = vec![String::from("Merhaba")];
    assert!(describe(&items, &items).is_none());
    assert!(describe(&[], &items).unwrap().contains("Merhaba"));
    for s in [
        "API key",
        "Parola",
        "123456",
        "me@example.com",
        "https://test",
        "••••",
    ] {
        assert!(!safe_line(s));
    }
}

// Render only our own synthetic label. The system picker is never opened here.
fn verify_ocr(m: MainThreadMarker, app: &NSApplication) {
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();
    let (window, label) = make_fixture(m);
    label.setStringValue(&ns("Yağmur başladı"));
    window.display();
    verify_stream(&window, &label);
    window.orderOut(None);
}
fn make_fixture(m: MainThreadMarker) -> (Retained<NSWindow>, Retained<NSTextField>) {
    // SAFETY: owned AppKit fixture, closed before dropping the owner.
    let window = unsafe {
        let w = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(m),
            rect(0., 0., 850., 710.),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        );
        w.setReleasedWhenClosed(false);
        w
    };
    let root = window.contentView().unwrap();
    window.setTitle(&ns("OpenRustDive · OCR test"));
    window.setBackgroundColor(Some(&NSColor::whiteColor()));
    let label = NSTextField::labelWithString(&ns(""), m);
    label.setDrawsBackground(true);
    label.setBackgroundColor(Some(&NSColor::whiteColor()));
    label.setTextColor(Some(&NSColor::blackColor()));
    label.setFont(Some(&NSFont::systemFontOfSize(13.)));
    label.setFrame(rect(36., 40., 620., 64.));
    root.addSubview(&label);
    window.center();
    window.orderFrontRegardless();
    (window, label)
}
thread_local! {static TEST_FILTER:RefCell<Option<Retained<SCContentFilter>>>=const{RefCell::new(None)};}
fn fixture_filter(window: &NSWindow) -> Retained<SCContentFilter> {
    use objc2_foundation::{NSDate, NSRunLoop};
    fn pump(since: Instant) {
        assert!(
            since.elapsed() < Duration::from_secs(8),
            "fixture timed out"
        );
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.02));
    }
    let id = window.windowNumber() as u32;
    let since = Instant::now();
    let done = RcBlock::new(move |raw: *mut SCShareableContent, err: *mut NSError| {
        if raw.is_null() || !err.is_null() {
            return;
        }
        // SAFETY: callback borrows current-process windows only. Foundation
        // retains both target and argument until the selector returns.
        unsafe {
            let windows = (*raw).windows();
            for i in 0..windows.count() {
                let w = windows.objectAtIndex(i);
                if w.windowID() != id
                    || w.owningApplication()
                        .is_none_or(|a| a.processID() != std::process::id() as i32)
                {
                    continue;
                }
                let f =
                    SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &w);
                let r: Retained<Reader> = msg_send![Reader::class(), new];
                r.performSelectorOnMainThread_withObject_waitUntilDone(
                    sel!(fixtureFilter:),
                    Some(&f),
                    false,
                );
                break;
            }
        }
    });
    // SAFETY: no desktop enumeration. Only the fixture's own process is visible.
    unsafe {
        SCShareableContent::getCurrentProcessShareableContentWithCompletionHandler(&done);
    }
    loop {
        pump(since);
        if let Some(f) = TEST_FILTER.with(|slot| slot.borrow_mut().take()) {
            break f;
        }
    }
}
fn verify_stream(window: &NSWindow, label: &NSTextField) {
    let id = window.windowNumber() as u32;
    let filter = fixture_filter(window);
    let feed = start(&filter).unwrap();
    for text in ["Yağmur başladı", "Bugün hava güneşli"] {
        label.setStringValue(&ns(text));
        window.display();
        let t = Instant::now();
        loop {
            assert!(t.elapsed() < Duration::from_secs(8));
            objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(
                &objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.02),
            );
            if let Ok(code) = feed.errors.try_recv() {
                panic!("fixture stream error {code}")
            }
            if let Ok((_, result)) = feed.frames.try_recv() {
                let (lines, hits) = result.unwrap();
                if lines.iter().any(|s| s == text) {
                    let mut pointer = guide::Pointer::new(window.mtm());
                    let (_, hit) = guide::answer(&format!("{text} nerede?"), &lines, &hits);
                    assert!(pointer.show(
                        (id, std::process::id() as i32),
                        hit.unwrap(),
                        window.frame().size
                    ));
                    pointer.hide();
                    println!("fixture stream match_ms={}", t.elapsed().as_millis());
                    break;
                }
            }
        }
    }
}
fn recognizer() -> Option<Retained<objc2_speech::SFSpeechRecognizer>> {
    use objc2_speech::SFSpeechRecognizer;
    unsafe {
        SFSpeechRecognizer::initWithLocale(
            SFSpeechRecognizer::alloc(),
            &objc2_foundation::NSLocale::localeWithLocaleIdentifier(&ns("tr-TR")),
        )
    }
}
