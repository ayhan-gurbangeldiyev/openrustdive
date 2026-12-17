//! Synthesized mouse and keyboard input through Quartz events.
//! Requires the Accessibility permission. Called only after a fresh approval
//! (or auto-approve for non-sensitive actions) from the agent session thread.
use core_foundation::{
    base::TCFType,
    boolean::CFBoolean,
    dictionary::{CFDictionary, CFDictionaryRef},
    string::{CFString, CFStringRef},
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventType, CGMouseButton, CGScrollEventUnit,
};
use objc2_foundation::NSPoint;
use openrustdive_agent::{Action, Button, Key, Modifiers, Screen};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::Duration,
};

const STOPPED: &str = "stopped by the user";

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

/// Whether this process may synthesize input. With `prompt`, macOS also lists
/// the app under Accessibility and offers to open Settings when it may not.
pub fn accessibility_granted(prompt: bool) -> bool {
    // SAFETY: The option key is an immutable framework string. The dictionary
    // holds a string key and a boolean value and outlives the call.
    unsafe {
        let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::from(prompt))]);
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef())
    }
}

/// Whether this process may capture the screen. Asks macOS once if `prompt`.
pub fn screen_granted(prompt: bool) -> bool {
    // SAFETY: Side-effect-free query, or the system prompt, with no arguments.
    unsafe { CGPreflightScreenCaptureAccess() || (prompt && CGRequestScreenCaptureAccess()) }
}

pub fn open_privacy_pane(anchor: &str) {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{anchor}"
        ))
        .status();
}

fn source() -> Option<objc2_core_foundation::CFRetained<CGEventSource>> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
}

fn post(event: Option<objc2_core_foundation::CFRetained<CGEvent>>) -> Result<(), String> {
    let event = event.ok_or("event could not be created")?;
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    Ok(())
}

fn flags(m: Modifiers) -> CGEventFlags {
    let mut f = CGEventFlags::empty();
    if m.command {
        f |= CGEventFlags::MaskCommand;
    }
    if m.shift {
        f |= CGEventFlags::MaskShift;
    }
    if m.option {
        f |= CGEventFlags::MaskAlternate;
    }
    if m.control {
        f |= CGEventFlags::MaskControl;
    }
    f
}

fn click(point: NSPoint, button: Button, double: bool) -> Result<(), String> {
    let src = source();
    let (down, up, b) = match button {
        Button::Left => (
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGMouseButton::Left,
        ),
        Button::Right => (
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGMouseButton::Right,
        ),
    };
    post(CGEvent::new_mouse_event(
        src.as_deref(),
        CGEventType::MouseMoved,
        point,
        CGMouseButton::Left,
    ))?;
    sleep(Duration::from_millis(40));
    for n in 1..=if double { 2 } else { 1 } {
        for kind in [down, up] {
            let e = CGEvent::new_mouse_event(src.as_deref(), kind, point, b)
                .ok_or("event could not be created")?;
            CGEvent::set_integer_value_field(Some(&e), CGEventField::MouseEventClickState, n);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&e));
            sleep(Duration::from_millis(15));
        }
    }
    Ok(())
}

fn key(key: Key, m: Modifiers) -> Result<(), String> {
    let code = key.mac_keycode().ok_or("unsupported key")?;
    let src = source();
    for down in [true, false] {
        let e = CGEvent::new_keyboard_event(src.as_deref(), code, down)
            .ok_or("event could not be created")?;
        CGEvent::set_flags(Some(&e), flags(m));
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&e));
        sleep(Duration::from_millis(12));
    }
    Ok(())
}

enum Piece<'a> {
    Units(&'a [u16]),
    Newline,
}

/// Split text into keyboard events, checking `stop` before each one.
fn pieces(
    text: &str,
    stop: &AtomicBool,
    mut emit: impl FnMut(Piece) -> Result<(), String>,
) -> Result<(), String> {
    let mut emit = |piece: Piece| {
        if stop.load(Ordering::Acquire) {
            return Err(STOPPED.to_owned());
        }
        emit(piece)
    };
    for line in text.split_inclusive('\n') {
        let (body, newline) = match line.strip_suffix('\n') {
            Some(body) => (body, true),
            None => (line, false),
        };
        let units: Vec<u16> = body.encode_utf16().collect();
        // Quartz accepts at most 20 UTF-16 units per event.
        for chunk in units.chunks(20) {
            emit(Piece::Units(chunk))?;
        }
        if newline {
            emit(Piece::Newline)?;
        }
    }
    Ok(())
}

fn type_text(text: &str, stop: &AtomicBool) -> Result<(), String> {
    let src = source();
    pieces(text, stop, |piece| {
        let chunk = match piece {
            Piece::Units(chunk) => chunk,
            Piece::Newline => return key(Key::Return, Modifiers::default()),
        };
        for down in [true, false] {
            let e = CGEvent::new_keyboard_event(src.as_deref(), 0, down)
                .ok_or("event could not be created")?;
            // SAFETY: The pointer and length describe a live UTF-16 slice.
            unsafe {
                CGEvent::keyboard_set_unicode_string(Some(&e), chunk.len() as _, chunk.as_ptr())
            };
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&e));
        }
        sleep(Duration::from_millis(8));
        Ok(())
    })
}

fn scroll(point: NSPoint, amount: i32) -> Result<(), String> {
    let src = source();
    post(CGEvent::new_mouse_event(
        src.as_deref(),
        CGEventType::MouseMoved,
        point,
        CGMouseButton::Left,
    ))?;
    sleep(Duration::from_millis(30));
    // Positive model amounts scroll down; Quartz uses negative deltas for that.
    post(CGEvent::new_scroll_wheel_event2(
        src.as_deref(),
        CGScrollEventUnit::Line,
        1,
        -amount,
        0,
        0,
    ))
}

fn open_app(name: &str) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-a")
        .arg(name)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("no application named {name}"))
    }
}

/// Execute one validated action against the screen captured most recently.
/// Nothing starts once `stop` is set, and typing ends at the next chunk.
pub fn execute(action: &Action, screen: Option<Screen>, stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Acquire) {
        return Err(STOPPED.into());
    }
    if !matches!(action, Action::OpenApp(_)) && !accessibility_granted(false) {
        return Err("Accessibility permission is not granted".into());
    }
    let at = |x, y| {
        let screen = screen.ok_or("no screenshot yet")?;
        let (px, py) = screen.to_points(x, y);
        Ok::<_, String>(NSPoint::new(px, py))
    };
    match action {
        Action::Click {
            x,
            y,
            button,
            double,
        } => click(at(*x, *y)?, *button, *double),
        Action::TypeText(text) => type_text(text, stop),
        Action::PressKey(k, m) => key(*k, *m),
        Action::Scroll { x, y, amount } => scroll(at(*x, *y)?, *amount),
        Action::OpenApp(name) => open_app(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_interrupts_typing_between_chunks() {
        let stop = AtomicBool::new(false);
        let mut typed = 0;
        let result = pieces(&"a".repeat(100), &stop, |_| {
            typed += 1;
            stop.store(typed == 2, Ordering::Release);
            Ok(())
        });
        assert_eq!(result, Err(STOPPED.to_owned()));
        assert_eq!(typed, 2);
    }

    #[test]
    fn typing_keeps_all_text_and_newlines() {
        let text = "Merhaba dünya, bu uzun bir satır\nikinci\n";
        let mut out = Vec::new();
        pieces(text, &AtomicBool::new(false), |piece| {
            match piece {
                Piece::Units(chunk) => out.extend_from_slice(chunk),
                Piece::Newline => out.push(u16::from(b'\n')),
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(String::from_utf16(&out).unwrap(), text);
    }

    #[test]
    fn nothing_runs_after_stop() {
        // The stop check comes first, so no event is ever created here.
        let action = Action::TypeText("x".into());
        assert_eq!(
            execute(&action, None, &AtomicBool::new(true)),
            Err(STOPPED.to_owned())
        );
    }
}
