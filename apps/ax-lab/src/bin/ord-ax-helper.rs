//! Single-use synthetic helper. No input control or personal content.
#![cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    forbid(unsafe_code)
)]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    std::process::exit(2)
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSFont,
        NSTextField, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::io::Read;
    let Some(nonce) = std::env::args()
        .nth(1)
        .filter(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    else {
        std::process::exit(2)
    };
    // Exit on parent pipe closure, even if the observer stops unexpectedly.
    std::thread::spawn(|| {
        let _ = std::io::stdin().read_exact(&mut [0]);
        std::process::exit(0)
    });
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let rect = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
    // SAFETY: Main-thread window retained throughout app.run().
    let w = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            rect(0., 0., 460., 160.),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    w.setTitle(&NSString::from_str("OpenRustDive · Read-only AX sample"));
    w.setAccessibilityIdentifier(Some(&NSString::from_str(&format!("window-{nonce}"))));
    let label = NSTextField::labelWithString(&NSString::from_str("Ready"), mtm);
    label.setFrame(rect(184., 60., 140., 42.));
    label.setFont(Some(&NSFont::boldSystemFontOfSize(28.)));
    let identifier = NSString::from_str(&format!("sample-{nonce}"));
    label.setAccessibilityIdentifier(Some(&identifier));
    // AppKit can vend the cell as the AXStaticText element.
    label
        .cell()
        .expect("sample cell")
        .setAccessibilityIdentifier(Some(&identifier));
    w.contentView().unwrap().addSubview(&label);
    w.center();
    app.finishLaunching();
    w.makeKeyAndOrderFront(None);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    println!("initialized");
    app.run();
}
