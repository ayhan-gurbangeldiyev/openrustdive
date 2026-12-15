use super::*;
pub(super) type Hits = Vec<(String, NSRect)>;
fn norm(s: &str) -> String {
    s.trim()
        .trim_end_matches(['?', '!', '.'])
        .replace('İ', "i")
        .replace('I', "ı")
        .to_lowercase()
}
pub(super) fn answer(input: &str, lines: &[String], hits: &Hits) -> (String, Option<NSRect>) {
    let s = norm(input);
    if matches!(
        s.as_str(),
        "ekranda ne var"
            | "ne görüyorsun"
            | "ekranı oku"
            | "ne yazıyor"
            | "ekranda ne yazıyor"
            | "oku"
    ) {
        return (
            describe(&[], lines)
                .map(|t| format!("Gördüğüm yazı: {t}"))
                .unwrap_or_else(|| "Okunabilir metin yok.".into()),
            None,
        );
    }
    let query = s
        .strip_prefix("göster ")
        .or_else(|| s.strip_suffix(" nerede"))
        .or_else(|| s.strip_suffix(" göster"))
        .or_else(|| s.strip_prefix("bul "));
    if let Some(q) = query {
        let q = q
            .trim_end_matches(" düğmesi")
            .trim_end_matches(" düğmesini")
            .trim_end_matches(" butonu")
            .trim();
        if q.chars().count() < 2 {
            return ("Hedefin adını söyle.".into(), None);
        }
        let exact = hits.iter().any(|(l, _)| norm(l) == q);
        let mut found = hits.iter().filter(|(l, _)| {
            if exact {
                norm(l) == q
            } else {
                norm(l).split_whitespace().any(|w| w == q)
            }
        });
        let Some((line, bounds)) = found.next() else {
            return ("Bu yazıyı seçili pencerede bulamadım.".into(), None);
        };
        if found.next().is_some() {
            return (
                "Birden fazla eşleşme var. Daha açık bir ad söyle.".into(),
                None,
            );
        }
        return (line.clone(), Some(*bounds));
    }
    (local_command(input, lines), None)
}

// Core Graphics uses top-left screen coordinates, Vision and AppKit use bottom-left.
fn anchor(frame: NSRect, b: NSRect, top: f64) -> NSPoint {
    NSPoint::new(
        frame.origin.x + frame.size.width * b.origin.x,
        top - frame.origin.y - frame.size.height
            + frame.size.height * (b.origin.y + b.size.height * 0.5),
    )
}
fn geometry(id: u32, pid: i32) -> Option<NSRect> {
    use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};
    let entries = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, id)?;
    if entries.count() != 1 {
        return None;
    }
    // SAFETY: Quartz returns a CFArray of toll-free bridged dictionaries.
    // Only numeric fields on the picked window are accessed.
    unsafe {
        let d = entries.value_at_index(0).cast::<AnyObject>().as_ref()?;
        let get = |o: &AnyObject, k: &str| -> Option<&AnyObject> {
            let v: *const AnyObject = msg_send![o,objectForKey:&*ns(k)];
            v.as_ref()
        };
        let num =
            |o: &AnyObject, k: &str| -> Option<f64> { Some(msg_send![get(o, k)?, doubleValue]) };
        if num(d, "kCGWindowNumber")? != id as f64
            || num(d, "kCGWindowOwnerPID")? != pid as f64
            || num(d, "kCGWindowIsOnscreen")? != 1.
        {
            return None;
        }
        let b = get(d, "kCGWindowBounds")?;
        Some(rect(
            num(b, "X")?,
            num(b, "Y")?,
            num(b, "Width")?,
            num(b, "Height")?,
        ))
    }
}
pub(super) struct Pointer {
    panel: Retained<NSPanel>,
    until: Instant,
    source: (u32, i32),
    frame: NSRect,
}
impl Pointer {
    pub(super) fn new(m: MainThreadMarker) -> Self {
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(m),
            rect(0., 0., 60., 52.),
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe {
            panel.setReleasedWhenClosed(false);
        }
        panel.setIgnoresMouseEvents(true);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHidesOnDeactivate(false);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setHasShadow(true);
        let label = NSTextField::labelWithString(&ns("➜"), m);
        label.setFont(Some(&NSFont::boldSystemFontOfSize(42.)));
        label.setTextColor(Some(&NSColor::systemOrangeColor()));
        label.setFrame(rect(3., 0., 57., 52.));
        panel.contentView().unwrap().addSubview(&label);
        Self {
            panel,
            until: Instant::now(),
            source: (0, 0),
            frame: rect(0., 0., 0., 0.),
        }
    }
    pub(super) fn hide(&self) {
        self.panel.orderOut(None);
    }
    pub(super) fn show(&mut self, id: (u32, i32), b: NSRect, size: NSSize) -> bool {
        let Some(frame) = geometry(id.0, id.1) else {
            return false;
        };
        if (frame.size.width - size.width).abs() > 2.
            || (frame.size.height - size.height).abs() > 2.
        {
            return false;
        }
        let Some(main) = NSScreen::screens(self.panel.mtm()).firstObject() else {
            return false;
        };
        let p = anchor(frame, b, main.frame().size.height);
        self.source = id;
        self.frame = frame;
        self.until = Instant::now() + Duration::from_secs(4);
        self.panel
            .setFrameOrigin(NSPoint::new(p.x - 51., p.y - 26.));
        self.panel.orderFrontRegardless();
        true
    }
    pub(super) fn tick(&self) {
        if self.panel.isVisible()
            && (Instant::now() >= self.until
                || geometry(self.source.0, self.source.1) != Some(self.frame))
        {
            self.hide()
        }
    }
}
#[test]
fn locate() {
    let b = rect(0.25, 0.5, 0.1, 0.1);
    let mut hits = vec![("Kaydet".to_owned(), b)];
    assert_eq!(answer("Kaydet nerede?", &[], &hits).1, Some(b));
    hits.push(hits[0].clone());
    assert_eq!(answer("göster kaydet", &[], &hits).1, None);
    assert_eq!(answer("Sil nerede", &[], &hits).1, None);
    assert_eq!(
        anchor(rect(-800., 100., 800., 400.), b, 900.),
        NSPoint::new(-600., 620.)
    );
}
