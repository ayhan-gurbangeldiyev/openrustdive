use super::*;

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
pub fn s(t: &str) -> Retained<NSString> {
    NSString::from_str(t)
}
pub fn view(m: MainThreadMarker, w: f64, h: f64) -> Retained<NSView> {
    NSView::initWithFrame(NSView::alloc(m), rect(0., 0., w, h))
}
pub fn amber() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.97, 0.45, 0.095, 1.)
}

pub struct Canvas<'a> {
    pub root: &'a NSView,
    pub owner: &'a Controller,
}
impl Canvas<'_> {
    pub fn frame(&self, x: f64, y: f64, w: f64, h: f64) -> NSRect {
        rect(x, self.root.bounds().size.height - y - h, w, h)
    }
    pub fn tile(&self, frame: NSRect, radius: f64, color: &NSColor) {
        let b = NSBox::new(self.owner.mtm());
        b.setBoxType(NSBoxType::Custom);
        b.setBorderWidth(0.);
        b.setCornerRadius(radius);
        b.setFillColor(color);
        b.setFrame(frame);
        if frame == self.root.bounds() {
            b.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable)
        }
        self.root.addSubview(&b);
    }
    pub fn line(&self, x: f64, y: f64, w: f64) {
        self.tile(self.frame(x, y, w, 1.), 0., &NSColor::separatorColor());
    }
    pub fn label(
        &self,
        text: &str,
        x: f64,
        y: f64,
        w: f64,
        size: f64,
        weight: f64,
    ) -> Retained<NSTextField> {
        let v = NSTextField::labelWithString(&s(language::text(text)), self.owner.mtm());
        v.setFont(Some(&NSFont::systemFontOfSize_weight(size, weight)));
        v.setFrame(self.frame(x - 2., y, w + 4., (size * 1.4).ceil()));
        v.setTextColor(Some(&NSColor::labelColor()));
        self.root.addSubview(&v);
        v
    }
    pub fn detail(&self, text: &str, x: f64, y: f64, w: f64) -> Retained<NSTextField> {
        let v = self.label(text, x, y, w, 12., 0.);
        v.setTextColor(Some(&NSColor::secondaryLabelColor()));
        v
    }
    pub fn emblem(&self, x: f64, y: f64, size: f64) {
        let v = NSImageView::imageViewWithImage(&self.owner.ui().logo, self.owner.mtm());
        v.setFrame(self.frame(x, y, size, size));
        v.setAccessibilityLabel(Some(&s("OpenRustDive")));
        self.root.addSubview(&v);
    }
    pub fn symbol(&self, name: &str, x: f64, y: f64, size: f64, color: &NSColor) {
        if let Some(img) =
            NSImage::imageWithSystemSymbolName_accessibilityDescription(&s(name), None)
        {
            let v = NSImageView::imageViewWithImage(&img, self.owner.mtm());
            v.setFrame(self.frame(x, y, size, size));
            v.setContentTintColor(Some(color));
            self.root.addSubview(&v);
        }
    }
    pub fn button(&self, text: &str, tag: isize, frame: NSRect) -> Retained<NSButton> {
        // SAFETY: The retained controller implements press: for our NSButtons.
        let b = unsafe {
            NSButton::buttonWithTitle_target_action(
                &s(language::text(text)),
                Some(self.owner),
                Some(sel!(press:)),
                self.owner.mtm(),
            )
        };
        b.setFrame(frame);
        b.setTag(tag);
        b.setFont(Some(&NSFont::systemFontOfSize_weight(13., 0.18)));
        self.root.addSubview(&b);
        b
    }
    pub fn voice_button(
        &self,
        title: &str,
        tag: isize,
        frame: NSRect,
        primary: bool,
    ) -> Retained<NSButton> {
        let ws = NSWorkspace::sharedWorkspace();
        let ui = self.owner.ui();
        let radius = frame.size.height * 0.5;
        let tint = if tag == voice_ui::END {
            NSColor::systemRedColor()
        } else {
            amber()
        };
        let strong = ws.accessibilityDisplayShouldIncreaseContrast();
        if !strong
            && !ui.export
            && !ui.solid
            && !ui.legacy
            && !ws.accessibilityDisplayShouldReduceTransparency()
            && objc2::available!(macos = 26.0)
        {
            let lens =
                NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(self.owner.mtm()), frame);
            lens.setCornerRadius(radius);
            if primary {
                lens.setTintColor(Some(&tint.colorWithAlphaComponent(0.48)));
            }
            self.root.addSubview(&lens);
        } else {
            self.tile(frame, radius, &NSColor::controlBackgroundColor());
            if primary {
                self.tile(frame, radius, &tint.colorWithAlphaComponent(0.26));
            }
        }
        let b = self.button(title, tag, frame);
        b.setBordered(strong);
        b.setFont(Some(&NSFont::systemFontOfSize_weight(
            13.,
            if primary { 0.38 } else { 0.17 },
        )));
        b
    }
    pub fn primary(&self, title: &str, tag: isize, frame: NSRect) {
        self.tile(
            frame,
            frame.size.height / 2.,
            &amber().colorWithAlphaComponent(0.26),
        );
        let b = self.button(title, tag, frame);
        b.setBordered(false);
        b.setFont(Some(&NSFont::systemFontOfSize_weight(13., 0.28)));
    }
    pub fn icon(&self, name: &str, description: &str, tag: isize, frame: NSRect, color: &NSColor) {
        let b = self.button("", tag, frame);
        let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &s(name),
            Some(&s(description)),
        )
        .expect("macOS 14 symbol");
        b.setImage(Some(&img));
        b.setBordered(false);
        b.setContentTintColor(Some(color));
        b.setToolTip(Some(&s(description)));
        b.setAccessibilityLabel(Some(&s(description)));
    }
}

#[derive(Default)]
pub struct Signal {
    pub time: Cell<f64>,
    pub reply: Cell<bool>,
}
define_class!(
    // SAFETY: Draws only in AppKit's main-thread drawing context. No input devices.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Signal]
    pub struct Wave;
    unsafe impl NSObjectProtocol for Wave {}
    impl Wave {
        #[unsafe(method(drawRect:))]
        fn draw(&self,_:NSRect) {
            let t=self.ivars().time.get();
            let reply=self.ivars().reply.get();
            let ink=if reply {NSColor::systemGreenColor()} else {amber()};
            ink.setFill();
            let level=motion::level(t);
            let count=5;
            let center=(count-1) as f64/2.;
            for i in 0..count {
                let x=i as f64;
                let envelope=(1.-((x-center)/(center+1.)).powi(2)).powi(2);
                let detail=(t*8.+x*1.33).sin()*0.5+0.5;
                let sound=if reply {0.25+0.75*detail}else{0.16+0.65*level+0.19*detail};
                let h=2.+12.*envelope*sound;
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(x*3.8,(18.-h)/2.,2.15,h),1.075,1.075).fill();
            }
        }
    }
);
pub fn surface(c: &Canvas<'_>, radius: f64, opaque: bool, legacy: bool) -> Retained<NSView> {
    let m = c.owner.mtm();
    let bounds = c.root.bounds();
    let workspace = NSWorkspace::sharedWorkspace();
    let contrast = workspace.accessibilityDisplayShouldIncreaseContrast();
    let compact = bounds.size.height <= motion::HEIGHT;
    let clear = compact
        && !contrast
        && !workspace.accessibilityDisplayShouldReduceTransparency()
        && !c.owner.ui().solid;
    let backing = if !clear {
        0.
    } else if opaque {
        0.66
    } else if legacy || !objc2::available!(macos = 26.0) {
        0.
    } else {
        0.42
    };
    // Wash is inserted behind the controls when the body is constructed.
    amber::wash(c.root, radius, backing);
    if opaque {
        let bg = view(m, bounds.size.width, bounds.size.height);
        if !clear {
            Canvas {
                root: &bg,
                owner: c.owner,
            }
            .tile(bounds, radius, &NSColor::windowBackgroundColor());
        }
        bg.addSubview(c.root);
        return bg;
    }
    if !legacy && objc2::available!(macos = 26.0) {
        let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(m), bounds);
        glass.setCornerRadius(radius);
        if clear {
            glass.setStyle(NSGlassEffectViewStyle::Clear);
        }
        glass.setContentView(Some(c.root));
        return Retained::into_super(glass);
    }
    let bg = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(m), bounds);
    bg.setMaterial(NSVisualEffectMaterial::Popover);
    bg.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    bg.setState(NSVisualEffectState::Active);
    bg.setWantsLayer(true);
    // SAFETY: A layer-backed NSView returns a borrowed CALayer. Both setters
    // have scalar arguments, on the main thread, while bg retains the layer.
    unsafe {
        let layer: *mut AnyObject = msg_send![&*bg, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer,setCornerRadius:radius];
            let _: () = msg_send![layer,setMasksToBounds:true];
        }
    }
    bg.addSubview(c.root);
    Retained::into_super(bg)
}

const EMBLEM: f64 = 56.;
pub fn dimensions(d: Demo) -> (f64, f64) {
    if d.phase == Idle && !d.expanded {
        (EMBLEM, EMBLEM)
    } else if !d.expanded {
        (motion::CANVAS, EMBLEM + motion::HEIGHT)
    } else if d.phase == Approval {
        (326., EMBLEM + 171.)
    } else {
        (326., EMBLEM + 144.)
    }
}

impl Controller {
    pub fn panel_view(&self, d: Demo, solid: bool) -> Retained<NSView> {
        let m = self.mtm();
        let ui = self.ui();
        let (w, h) = dimensions(d);
        let outer = view(m, w, h);
        let previous = ui.compact.take().map(|c| (c.width(), c.last_caption()));
        let idle = d.phase == Idle;
        if !d.expanded {
            let mark = amber::mount(self, &outer, solid, d);
            if !idle {
                let compact = motion::Capsule::new(self, &outer, mark, solid, d, previous);
                ui.compact.replace(Some(std::rc::Rc::new(compact)));
            }
            return outer;
        }
        let radius = 24.;
        let root = view(m, w, h - EMBLEM);
        let c = Canvas {
            root: &root,
            owner: self,
        };

        let quiet = NSColor::secondaryLabelColor();
        let title = if idle {
            "OpenRustDive"
        } else {
            d.phase.title()
        };
        c.label(title, 17., 8., 237., 14., 0.28);
        c.detail(
            if idle {
                "Choose a sample command"
            } else {
                d.subtitle()
            },
            17.,
            28.,
            266.,
        );
        if d.phase == Approval {
            c.symbol("hand.raised.fill", 277., 14., 26., &amber());
        } else {
            c.icon(
                "gearshape",
                "Settings (⌘,)",
                SETTINGS,
                c.frame(w - 46., 12., 30., 30.),
                &quiet,
            );
        }
        {
            c.line(18., 54., 290.);
            if d.phase == Approval {
                c.label("Preview this change once?", 18., 67., 291., 14., 0.27);
                c.detail(
                    "Only the sample plays. No task or file will change.",
                    18.,
                    91.,
                    293.,
                );
                c.button("Decline", STOP, c.frame(70., 121., 102., 32.));
                c.primary("Preview Once", PREVIEW, c.frame(178., 121., 130., 32.));
            } else if matches!(d.phase, Error | Disconnected) {
                c.button("Report an Issue", ISSUE, c.frame(13., 65., 146., 33.));
                c.button("Back to Idle", STOP, c.frame(167., 65., 146., 33.));
                c.detail("Local draft only. Nothing is sent.", 18., 109., 290.);
            } else {
                for (i, (title, tag)) in [("Complete task", PLAY), ("Reopen task", REOPEN)]
                    .into_iter()
                    .enumerate()
                {
                    c.button(title, tag, c.frame(13. + i as f64 * 154., 65., 146., 33.))
                        .setEnabled(idle);
                }
                c.symbol("lock.fill", 16., 109., 16., &quiet);
                c.detail(
                    if idle {
                        "Offline preview  ·  Microphone off"
                    } else {
                        "Stop to choose another command"
                    },
                    37.,
                    109.,
                    219.,
                );
                c.icon(
                    "questionmark.circle",
                    "Welcome & privacy",
                    WELCOME,
                    c.frame(280., 102., 30., 30.),
                    &quiet,
                );
            }
        }
        let bg = surface(&c, radius, solid, ui.legacy);
        outer.addSubview(&bg);
        amber::mount(self, &outer, solid, d);
        outer
    }
}
