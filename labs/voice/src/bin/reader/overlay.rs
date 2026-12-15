use super::*;

pub(super) struct Overlay {
    panel: Retained<NSPanel>,
    label: Retained<NSTextField>,
    expires: Option<Instant>,
}

impl Overlay {
    pub(super) fn new(m: MainThreadMarker) -> Self {
        let bounds = rect(0., 0., 540., 92.);
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(m),
            bounds,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: retained by Ui for the application lifetime.
        unsafe {
            panel.setReleasedWhenClosed(false);
        }
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        panel.setHasShadow(true);
        panel.setLevel(NSFloatingWindowLevel);
        let root = NSView::initWithFrame(NSView::alloc(m), bounds);
        let logo = NSImage::initWithData(
            NSImage::alloc(),
            &objc2_foundation::NSData::with_bytes(include_bytes!(
                "../../../../../branding/OpenRustDiveLogo-transparent.png"
            )),
        )
        .unwrap();
        let mark = NSImageView::initWithFrame(NSImageView::alloc(m), rect(15., 27., 38., 38.));
        mark.setImage(Some(&logo));
        root.addSubview(&mark);
        let label = NSTextField::wrappingLabelWithString(&ns(""), m);
        label.setFont(Some(&NSFont::systemFontOfSize(16.)));
        label.setFrame(rect(67., 10., 454., 70.));
        root.addSubview(&label);
        if objc2::available!(macos = 26.0) {
            let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(m), bounds);
            glass.setCornerRadius(25.);
            glass.setContentView(Some(&root));
            panel.setContentView(Some(&glass));
        } else {
            let bg = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(m), bounds);
            bg.setMaterial(NSVisualEffectMaterial::Popover);
            bg.setState(NSVisualEffectState::Active);
            bg.addSubview(&root);
            panel.setContentView(Some(&bg));
        }
        Self {
            panel,
            label,
            expires: None,
        }
    }
    pub(super) fn show(&mut self, text: &str) {
        let Some(screen) = NSScreen::mainScreen(self.panel.mtm()) else {
            return;
        };
        let frame = screen.visibleFrame();
        let line = text.chars().take(145).collect::<String>();
        self.label.setStringValue(&ns(&line));
        let h = self
            .label
            .cell()
            .map(|c| c.cellSizeForBounds(rect(0., 0., 454., 200.)).height)
            .unwrap_or(64.)
            .clamp(22., 70.);
        self.label.setFrame(rect(67., (92. - h) / 2., 454., h));
        self.panel.setFrameOrigin(NSPoint::new(
            frame.origin.x + (frame.size.width - 540.) / 2.,
            frame.origin.y + 36.,
        ));
        self.panel.orderFrontRegardless();
        self.expires = Some(Instant::now() + Duration::from_secs(5));
    }
    pub(super) fn hide(&mut self) {
        self.panel.orderOut(None);
        self.label.setStringValue(&ns(""));
        self.expires = None;
    }
    pub(super) fn tick(&mut self) {
        if self.expires.is_some_and(|t| Instant::now() >= t) {
            self.hide()
        }
    }
    pub(super) fn check(&self) {
        assert!(self.panel.ignoresMouseEvents() && !self.panel.isKeyWindow());
        assert!(self.panel.isVisible());
    }
}
