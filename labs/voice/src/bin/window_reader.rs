//! Standalone local-only reader. Never enumerate the desktop or read saved keys.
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

fn recognize(handler: &VNImageRequestHandler) -> Result<Vec<String>, isize> {
    let request = VNRecognizeTextRequest::new();
    request.setMinimumTextHeight(0.006);
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&[ns("tr-TR"), ns("en-US")]));
    let requests = NSArray::<VNRequest>::from_slice(&[&request]);
    handler
        .performRequests_error(&requests)
        .map_err(|e| e.code())?;
    let results = request.results().ok_or(-1isize)?;
    let mut lines = Vec::new();
    for i in 0..results.count().min(32) {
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
        if !lines.iter().any(|s| s == line) {
            lines.push(line.to_owned());
        }
        if lines.len() == 10 {
            break;
        }
    }
    Ok(lines)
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
type Frame = (Instant, Result<Vec<String>, isize>);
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
fn target(filter: &SCContentFilter) -> Option<(u32, i32)> {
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
        if id == 0 || pid <= 0 || pid == std::process::id() as i32 {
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
}
struct Ui {
    window: Retained<NSWindow>,
    status: Retained<NSTextField>,
    button: Retained<NSButton>,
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

    fn stop(&mut self, reason: &str) {
        self.reading = None;
        self.selecting = false;
        self.next_phrase = None;
        // SAFETY: main-thread owned synthesizer.
        unsafe {
            self.synth
                .stopSpeakingAtBoundary(AVSpeechBoundary::Immediate);
        }
        if self.probe {
            eprintln!("stop {reason}");
        }
        self.status.setStringValue(&ns(reason));
        self.button.setTitle(&ns("Pencere seç"));
    }
    fn tick(&mut self) {
        let Some(read) = self.reading.as_mut() else {
            return;
        };
        if !self.window.isVisible()
            || self.window.isMiniaturized()
            || read.started.elapsed() >= LIMIT
            || target(&read.filter) != Some(read.identity)
        {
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
            let lines = match result {
                Ok(lines) => lines,
                Err(code) => {
                    self.stop(&format!("Metin tanıma hatası ({code})."));
                    return;
                }
            };
            if self.probe && (!read.received || lines != read.old) {
                eprintln!(
                    "frame_ms={} ocr_ms={} readable={} fixture_match={}",
                    read.started.elapsed().as_millis(),
                    since.elapsed().as_millis(),
                    !lines.is_empty(),
                    lines.iter().any(|l| l == "Bugün hava güneşli")
                );
            }
            read.received = true;
            if lines != read.old {
                self.next_phrase = if self.probe {
                    lines
                        .iter()
                        .find(|l| l.as_str() == "Bugün hava güneşli" && !read.old.contains(l))
                        .cloned()
                } else {
                    describe(&read.old, &lines)
                };
                read.old = lines;
            }
            self.status.setStringValue(&ns(if read.old.is_empty() {
                "Görüntü alındı · Okunabilir yazı bekleniyor"
            } else {
                "Tek pencere açık · Yeni yazılar seslendiriliyor"
            }));
        }
        // SAFETY: all speech is plain text, on the main thread. No SSML,
        // argument interpolation, network connection or OS commands.
        unsafe {
            if !self.synth.isSpeaking()
                && let Some(phrase) = self.next_phrase.take()
            {
                if self.probe {
                    eprintln!("speech_ms={}", read.started.elapsed().as_millis());
                }
                self.speak(&phrase);
                self.status
                    .setStringValue(&ns("Türkçe seslendirme başladı"));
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
                let Some((filter,id))=filter.and_then(|f|target(f).map(|id|(f,id))) else {ui.stop("Tek bir farklı uygulama penceresi seç.");return};
                let feed=match start(filter){Ok(v)=>v,Err(code)=>{ui.stop(&format!("Akış başlatılamadı ({code})."));return}};ui.reading=Some(Reading{filter:filter.retain(),identity:id,started:Instant::now(),feed,received:false,old:Vec::new()});
                ui.status.setStringValue(&ns("Tek pencere · Metin tanınıyor…"));
                ui.button.setTitle(&ns("Durdur"));
            });
        }
        #[unsafe(method(testVoice:))]
        fn test_voice(&self,_:&NSButton){
            with_ui(|ui|{
                if ui.reading.is_some() || ui.selecting {return}
                ui.speak("Merhaba. Türkçe ses denemesi.");
                ui.status.setStringValue(&ns("Ses denemesi · Paylaşım kapalı"));
            });
        }
        #[unsafe(method(toggle:))]
        fn toggle(&self,_:&NSButton){
            let mut present=false;
            with_ui(|ui|{
                if ui.reading.is_some()||ui.selecting{ui.stop("Okuma kapalı.");return}
                if ui.probe {eprintln!("picker");} ui.selecting=true;
                ui.button.setTitle(&ns("Vazgeç"));
                ui.status.setStringValue(&ns("Paylaşılacak tek pencereyi seç."));
                present=true;
            });
            // SAFETY: the singleton is configured once for single windows.
            if present {unsafe{SCContentSharingPicker::sharedPicker().present();}}
        }
        #[unsafe(method(tick:))]
        fn tick(&self,_:Option<&AnyObject>){
            let mut closed=false;
            with_ui(|ui|{closed = !ui.window.isVisible();ui.tick();});
            if closed {if let Some(m)=MainThreadMarker::new(){NSApplication::sharedApplication(m).terminate(None);} return}
            // SAFETY: tick: is this one-argument selector on the main loop.
            unsafe{self.performSelector_withObject_afterDelay(sel!(tick:),None,0.04);}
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
    if std::env::args().any(|a| a == "--verify-ocr") {
        autoreleasepool(|_| verify_ocr(m, &app));
        return;
    }
    let reader = autoreleasepool(|_| {
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        // SAFETY: no ivars, inherited NSObject initializer. Disable release
        // on close because Rust retains the window for the session.
        let reader: Retained<Reader> = unsafe { msg_send![Reader::class(), new] };
        let win = unsafe {
            let w = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(m),
                rect(0., 0., 492., 216.),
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
        label("Tek pencere · Hızlı Türkçe", 165., 21.);
        label(
            "Yeni metinler 90 saniye boyunca bu Mac’te sesli okunur.",
            134.,
            13.,
        );
        label(
            "Özel bilgi içermeyen bir pencere seç. Buluta veri gönderilmez.",
            112.,
            13.,
        );
        let status = label("Hazır · Paylaşım kapalı", 72., 14.);
        // SAFETY: main-thread target implements toggle: for one NSButton.
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &ns("Pencere seç"),
                Some(&*reader),
                Some(sel!(toggle:)),
                m,
            )
        };
        button.setFrame(rect(180., 15., 292., 44.));
        let test = unsafe {
            NSButton::buttonWithTitle_target_action(
                &ns("Sesi dene"),
                Some(&*reader),
                Some(sel!(testVoice:)),
                m,
            )
        };
        test.setFrame(rect(20., 15., 155., 44.));
        root.addSubview(&test);
        root.addSubview(&button);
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
                    button,
                    status,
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
        win.makeKeyAndOrderFront(None);
        app.activate();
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
    label.setStringValue(&ns("Yağmur başladı"));
    window.display();
    verify_stream(&window, &label);
    window.orderOut(None);
}

thread_local! {static TEST_FILTER:RefCell<Option<Retained<SCContentFilter>>>=const{RefCell::new(None)};}
fn verify_stream(window: &NSWindow, label: &NSTextField) {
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
    let filter = loop {
        pump(since);
        if let Some(f) = TEST_FILTER.with(|slot| slot.borrow_mut().take()) {
            break f;
        }
    };
    let feed = start(&filter).unwrap();
    for text in ["Yağmur başladı", "Bugün hava güneşli"] {
        label.setStringValue(&ns(text));
        window.display();
        let t = Instant::now();
        loop {
            pump(t);
            if let Ok(code) = feed.errors.try_recv() {
                panic!("fixture stream error {code}")
            }
            if let Ok((_, result)) = feed.frames.try_recv() {
                let lines = result.unwrap();
                if lines.iter().any(|s| s == text) {
                    println!("fixture stream match_ms={}", t.elapsed().as_millis());
                    break;
                }
            }
        }
    }
}
