//! One screenshot of the main display, excluding this app's own windows.
use block2::RcBlock;
use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSBitmapImageRepPropertyKey, NSImageCompressionFactor,
};
use objc2_core_graphics::{CGImage, CGMainDisplayID};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber};
use objc2_screen_capture_kit::{
    SCContentFilter, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration, SCWindow,
};
use openrustdive_agent::Screen;
use tokio::sync::oneshot;

/// Longest edge of the image sent to the model, in pixels.
const MAX_EDGE: f64 = 1280.0;

pub struct Frame {
    pub jpeg: Vec<u8>,
    pub screen: Screen,
}

fn encode(image: &CGImage) -> Option<Vec<u8>> {
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    let factor = NSNumber::new_f64(0.6);
    // SAFETY: The property key is an immutable AppKit constant and the value an NSNumber.
    let data = unsafe {
        let key: &NSBitmapImageRepPropertyKey = NSImageCompressionFactor;
        let props: Retained<NSDictionary<NSBitmapImageRepPropertyKey, AnyObject>> =
            NSDictionary::from_retained_objects(
                &[key],
                &[Retained::into_super(Retained::into_super(factor)).into()],
            );
        bitmap.representationUsingType_properties(NSBitmapImageFileType::JPEG, &props)
    }?;
    Some(data.to_vec())
}

/// Capture the main display at most `MAX_EDGE` pixels wide or tall.
pub async fn capture() -> Result<Frame, &'static str> {
    let (tx, rx) = oneshot::channel::<Result<Frame, &'static str>>();
    let tx = std::sync::Mutex::new(Some(tx));
    let tx = std::sync::Arc::new(tx);
    let send = {
        let tx = tx.clone();
        move |r: Result<Frame, &'static str>| {
            if let Some(tx) = tx.lock().ok().and_then(|mut t| t.take()) {
                let _ = tx.send(r);
            }
        }
    };
    let content = RcBlock::new(move |raw: *mut SCShareableContent, err: *mut NSError| {
        let send = send.clone();
        // SAFETY: Framework objects are borrowed only for the callback lifetime.
        unsafe {
            if raw.is_null() || !err.is_null() {
                send(Err("Ekran kaydı izni yok veya ekran okunamadı."));
                return;
            }
            let content = &*raw;
            let main = CGMainDisplayID();
            let displays = content.displays();
            let Some(display) = (0..displays.count())
                .map(|i| displays.objectAtIndex(i))
                .find(|d| d.displayID() == main)
            else {
                send(Err("Ana ekran bulunamadı."));
                return;
            };
            let me = std::process::id() as i32;
            let apps = content.applications();
            let own: Vec<Retained<SCRunningApplication>> = (0..apps.count())
                .map(|i| apps.objectAtIndex(i))
                .filter(|a| a.processID() == me)
                .collect();
            let own = NSArray::from_retained_slice(&own);
            let none: Retained<NSArray<SCWindow>> = NSArray::new();
            let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
                SCContentFilter::alloc(),
                &display,
                &own,
                &none,
            );
            let frame = display.frame();
            let (w, h) = (frame.size.width, frame.size.height);
            if w < 1.0 || h < 1.0 {
                send(Err("Ana ekran boyutu geçersiz."));
                return;
            }
            let scale = (MAX_EDGE / w.max(h)).min(2.0);
            let cfg = SCStreamConfiguration::new();
            cfg.setWidth((w * scale).round() as usize);
            cfg.setHeight((h * scale).round() as usize);
            cfg.setShowsCursor(true);
            let screen = Screen {
                origin_x: frame.origin.x,
                origin_y: frame.origin.y,
                width: w,
                height: h,
            };
            let done = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
                if !error.is_null() || image.is_null() {
                    send(Err("Ekran görüntüsü alınamadı."));
                    return;
                }
                match encode(&*image) {
                    Some(jpeg) => send(Ok(Frame { jpeg, screen })),
                    None => send(Err("Ekran görüntüsü kodlanamadı.")),
                }
            });
            SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
                &filter,
                &cfg,
                Some(&done),
            );
        }
    });
    // SAFETY: ScreenCaptureKit copies the completion block. Only a channel sender escapes.
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&content) };
    tokio::time::timeout(std::time::Duration::from_secs(3), rx)
        .await
        .map_err(|_| "Ekran görüntüsü zaman aşımına uğradı.")?
        .map_err(|_| "Ekran görüntüsü alınamadı.")?
}
