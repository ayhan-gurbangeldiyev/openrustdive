//! macOS 14.4+ isolated fixture. Never captures a display or an external window.
use block2::RcBlock;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, rc::autoreleasepool};
use objc2_app_kit::*;
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSDate, NSError, NSPoint, NSRect, NSRunLoop, NSSize, NSString};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Sample {
    Amber,
    Blue,
    Unknown,
}
fn classify(r: f64, g: f64, b: f64) -> Sample {
    if r > 0.76 && g > 0.24 && g < 0.73 && b < 0.32 {
        Sample::Amber
    } else if b > 0.75 && r < 0.33 && g < 0.74 {
        Sample::Blue
    } else {
        Sample::Unknown
    }
}
fn inspect(image: &CGImage) -> Sample {
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    let (w, h) = (bitmap.pixelsWide(), bitmap.pixelsHigh());
    if w < 40 || h < 40 || w > 1024 || h > 1024 {
        return Sample::Unknown;
    }
    let Some(pixel) = bitmap
        .colorAtX_y(w / 2, h / 2)
        .and_then(|p| p.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
    else {
        return Sample::Unknown;
    };
    if pixel.alphaComponent() < 0.98 {
        return Sample::Unknown;
    }
    classify(
        pixel.redComponent(),
        pixel.greenComponent(),
        pixel.blueComponent(),
    )
}
fn capture(id: u32) -> mpsc::Receiver<Result<Sample, &'static str>> {
    let (tx, rx) = mpsc::channel();
    // SAFETY: ScreenCaptureKit copies both Objective-C completion blocks. Only
    // channel senders, the deadline and a numeric fixture ID escape this call.
    let since = Instant::now();
    let content = RcBlock::new(move |raw: *mut SCShareableContent, err: *mut NSError| {
        // SAFETY: Framework objects are borrowed only for the callback lifetime.
        unsafe {
            if raw.is_null() || !err.is_null() {
                let _ = tx.send(Err("content unavailable"));
                return;
            }
            let windows = (*raw).windows();
            for i in 0..windows.count() {
                let w = windows.objectAtIndex(i);
                if w.windowID() != id {
                    continue;
                }
                if !w.isOnScreen()
                    || w.owningApplication()
                        .is_none_or(|app| app.processID() != std::process::id() as i32)
                    || since.elapsed() >= Duration::from_secs(3)
                {
                    break;
                }
                let filter =
                    SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &w);
                let cfg = SCStreamConfiguration::new();
                cfg.setWidth(320);
                cfg.setHeight(200);
                cfg.setShowsCursor(false);
                let out = tx.clone();
                let done = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
                    let result = if !error.is_null() || image.is_null() {
                        Err("image unavailable")
                    } else if since.elapsed() >= Duration::from_secs(3) {
                        Err("expired")
                    } else {
                        Ok(inspect(&*image))
                    };
                    let _ = out.send(result);
                });
                SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
                    &filter,
                    &cfg,
                    Some(&done),
                );
                return;
            }
            let _ = tx.send(Err("fixture identity unavailable"));
        }
    });
    // SAFETY: 14.4 availability checked before entering the lab. No fallback
    // to the unrestricted shareable-content query.
    unsafe {
        SCShareableContent::getCurrentProcessShareableContentWithCompletionHandler(&content);
    }
    rx
}
fn pump() {
    NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.005));
}
fn run() -> Result<(), &'static str> {
    if !objc2::available!(macos = 14.4) {
        return Err("requires macOS 14.4");
    }
    let m = MainThreadMarker::new().ok_or("main thread required")?;
    let app = NSApplication::sharedApplication(m);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();
    // SAFETY: The window remains owned until all accepted results are checked.
    let win = unsafe {
        let w = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(m),
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(320., 200.)),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        );
        w.setReleasedWhenClosed(false);
        w
    };
    win.setTitle(&NSString::from_str("OpenRustDive · Local window test"));
    win.center();
    win.setOpaque(true);
    win.orderFrontRegardless();
    let id = u32::try_from(win.windowNumber()).map_err(|_| "invalid window")?;
    if id == 0 {
        return Err("no window");
    }
    for expected in [Sample::Amber, Sample::Blue] {
        let rgb = if expected == Sample::Amber {
            (0.98, 0.48, 0.08)
        } else {
            (0.1, 0.4, 0.97)
        };
        win.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            rgb.0, rgb.1, rgb.2, 1.,
        )));
        win.display();
        for _ in 0..20 {
            pump();
        }
        let start = Instant::now();
        let rx = capture(id);
        let actual = loop {
            if start.elapsed() >= Duration::from_secs(3) {
                return Err("capture timed out");
            }
            if let Ok(result) = rx.try_recv() {
                break result?;
            }
            pump();
        };
        if start.elapsed() >= Duration::from_secs(3)
            || !win.isVisible()
            || win.windowNumber() != id as isize
            || actual != expected
        {
            return Err("unexpected or stale sample");
        }
        println!(
            "validated={actual:?} request_to_result_us={}",
            start.elapsed().as_micros()
        );
        let tr = std::env::args().any(|x| x == "--speak-tr");
        if tr || std::env::args().any(|x| x == "--speak") {
            let phrase = match (tr, actual) {
                (true, Sample::Amber) => "Test penceresi turuncu.",
                (true, Sample::Blue) => "Test penceresi mavi.",
                (false, Sample::Amber) => "The test window is orange.",
                (false, Sample::Blue) => "The test window is blue.",
                (_, Sample::Unknown) => return Err("unknown color"),
            };
            let mut speech = std::process::Command::new("/usr/bin/say");
            if tr {
                speech.args(["-v", "Yelda"]);
            }
            if !speech.arg(phrase).status().is_ok_and(|r| r.success()) {
                return Err("speech failed");
            }
        }
    }
    win.orderOut(None);
    Ok(())
}
fn main() -> Result<(), &'static str> {
    autoreleasepool(|_| run())
}
#[test]
fn reject_unknown() {
    assert_eq!(classify(0., 0., 0.), Sample::Unknown);
    assert_eq!(classify(1., 1., 1.), Sample::Unknown);
    assert_eq!(classify(0.95, 0.5, 0.1), Sample::Amber);
    assert_eq!(classify(0.1, 0.4, 0.93), Sample::Blue);
}
