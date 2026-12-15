//! A live AppKit mask over the original artwork. No derived logo file.
use super::*;

fn gradient(path: &NSBezierPath, start: &NSColor, end: &NSColor, angle: f64) {
    if let Some(g) = NSGradient::initWithStartingColor_endingColor(NSGradient::alloc(), start, end)
    {
        g.drawInBezierPath_angle(path, angle);
    }
}

// Follow the 23 rounded teeth around (626, 595) in the 1254 px master.
// The five apertures, highlights and cursor come directly from the original.
fn silhouette(scale: f64) -> Retained<NSBezierPath> {
    let path = NSBezierPath::bezierPath();
    let vertex = |i: i32| {
        let theta = std::f64::consts::PI * i as f64 / 23.;
        let r = if i % 2 == 0 { 26.35 } else { 21.15 };
        NSPoint::new(28. + scale * r * theta.sin(), 28. + scale * r * theta.cos())
    };
    let toward =
        |p: NSPoint, q: NSPoint| NSPoint::new(0.79 * p.x + 0.21 * q.x, 0.79 * p.y + 0.21 * q.y);
    for i in 0..46 {
        let point = vertex(i);
        let start = toward(point, vertex(i - 1));
        if i == 0 {
            path.moveToPoint(start)
        } else {
            path.lineToPoint(start)
        }
        path.curveToPoint_controlPoint(toward(point, vertex(i + 1)), point);
    }
    path.closePath();
    path
}

// Travel along the pointer's axis, then settle back at its exact origin.
fn displacement(progress: f64) -> f64 {
    5. * progress * (1. - progress)
}

// Trace the original pointer in master-image coordinates. Only the narrow
// band between the two paths is tinted, leaving its centre transparent.
fn pointer_edge(scale: f64, offset: f64) {
    let band = NSBezierPath::bezierPath();
    band.setWindingRule(NSWindingRule::EvenOdd);
    for k in [1.045, 0.953] {
        let factor = scale * k * 51. / 876.;
        let point = |x: f64, y: f64| {
            NSPoint::new(
                28. + (x - 626.) * factor - offset,
                28. + (595. - y) * factor + offset,
            )
        };
        band.moveToPoint(point(491., 522.));
        band.curveToPoint_controlPoint1_controlPoint2(
            point(560., 462.),
            point(483., 477.),
            point(518., 447.),
        );
        band.lineToPoint(point(752., 540.));
        band.curveToPoint_controlPoint1_controlPoint2(
            point(752., 620.),
            point(789., 553.),
            point(790., 604.),
        );
        band.lineToPoint(point(694., 644.));
        band.curveToPoint_controlPoint1_controlPoint2(
            point(665., 675.),
            point(677., 651.),
            point(671., 663.),
        );
        band.lineToPoint(point(639., 735.));
        band.curveToPoint_controlPoint1_controlPoint2(
            point(563., 730.),
            point(622., 771.),
            point(577., 768.),
        );
        band.closePath();
    }
    gradient(
        &band,
        &NSColor::colorWithSRGBRed_green_blue_alpha(1., 0.84, 0.54, 0.80),
        &NSColor::colorWithSRGBRed_green_blue_alpha(1., 0.31, 0.03, 0.94),
        -56.,
    );
}

pub struct MarkState {
    progress: Cell<Option<f64>>,
    scale: Cell<f64>,
    logo: Retained<NSImage>,
    opaque: bool,
    press: Cell<Option<NSPoint>>,
    dragged: Cell<bool>,
}
define_class!(
    // SAFETY: An NSButton owned by this panel. Only gestures beginning on
    // this button can move its window, with no global event monitoring.
    #[unsafe(super = NSButton)]
    #[thread_kind = MainThreadOnly]
    #[ivars = MarkState]
    pub struct Mark;
    unsafe impl NSObjectProtocol for Mark {}
    impl Mark {
        #[unsafe(method(isFlipped))]
        fn flipped(&self)->bool{false}
        #[unsafe(method(drawRect:))]
        fn draw(&self,_:NSRect) {
            let scale=self.ivars().scale.get();
            let path=silhouette(scale);
            let white=NSColor::whiteColor();
            NSGraphicsContext::saveGraphicsState_class();
            path.addClip();
            let size=self.ivars().logo.size();
            let src=rect(size.width*188./1254.,size.height*221./1254.,size.width*876./1254.,size.height*876./1254.);
            let alpha=if self.ivars().opaque{1.}else{0.49};
            let draw_logo=|shift:f64| self.ivars().logo.drawInRect_fromRect_operation_fraction(
                rect(28.-25.5*scale-shift,28.-25.5*scale+shift,51.*scale,51.*scale),src,NSCompositingOperation::SourceOver,alpha);
            let progress=self.ivars().progress.get();
            if let Some(p)=progress {
                // Two disjoint clips over the same PNG. The 11.75 pt disk
                // includes the cursor at full travel but excludes the gear.
                let center=rect(16.25,16.25,23.5,23.5);
                let outer=NSBezierPath::bezierPathWithRect(self.bounds());
                outer.appendBezierPathWithOvalInRect(center);
                outer.setWindingRule(NSWindingRule::EvenOdd);
                NSGraphicsContext::saveGraphicsState_class();
                outer.addClip();
                draw_logo(0.);
                NSGraphicsContext::restoreGraphicsState_class();
                NSGraphicsContext::saveGraphicsState_class();
                NSBezierPath::bezierPathWithOvalInRect(center).addClip();
                draw_logo(displacement(p));
                NSGraphicsContext::restoreGraphicsState_class();
            } else {
                draw_logo(0.);
            }
            gradient(&path,&white.colorWithAlphaComponent(0.48),
                &amber().colorWithAlphaComponent(0.015),-58.);
            pointer_edge(scale, progress.map_or(0.,displacement));
            if self.isHighlighted(){
                white.colorWithAlphaComponent(0.22).setFill();
                path.fill();
            }
            NSGraphicsContext::restoreGraphicsState_class();
            white.colorWithAlphaComponent(0.46).setStroke();
            path.setLineWidth(0.65);
            path.stroke();
        }
        #[unsafe(method(rightMouseDown:))]
        fn commands(&self,_:&NSEvent){
            if self.isEnabled(){
                let previous=self.tag();
                self.setTag(TOGGLE);
                // SAFETY: Invoke the installed local action for this retained button.
                unsafe{self.performClick(None)}
                self.setTag(previous);
            }
        }
        #[unsafe(method(mouseDown:))]
        fn begin(&self,event:&NSEvent) {
            self.ivars().press.set(Some(event.locationInWindow()));
            self.ivars().dragged.set(false);
            self.setHighlighted(true);
        }
        #[unsafe(method(mouseDragged:))]
        fn drag(&self,event:&NSEvent) {
            if let (Some(w),Some(start))=(self.window(),self.ivars().press.get()){
                let p=event.locationInWindow();
                let (dx,dy)=(p.x-start.x,p.y-start.y);
                if self.ivars().dragged.get() || dx.hypot(dy)>3. {
                    self.ivars().dragged.set(true);
                    self.setHighlighted(false);
                    let origin=w.frame().origin;
                    w.setFrameOrigin(NSPoint::new(origin.x+dx,origin.y+dy));
                }
            }
        }
        #[unsafe(method(mouseUp:))]
        fn finish(&self,_:&NSEvent){
            self.setHighlighted(false);
            if self.ivars().dragged.get() && let Some(w)=self.window() && let Some(screen)=w.screen(){
                let f=screen.visibleFrame();
                let frame=w.frame();
                let x=frame.origin.x.max(f.origin.x).min(f.origin.x+f.size.width-frame.size.width);
                let y=frame.origin.y.max(f.origin.y).min(f.origin.y+f.size.height-frame.size.height);
                w.setFrameOrigin(NSPoint::new(x,y));
            }
            if self.ivars().press.take().is_some() && !self.ivars().dragged.get() && self.isEnabled(){
                // SAFETY: Sends only our installed press: action for this button.
                unsafe{self.performClick(None)}
            }
        }
    }
);

impl Mark {
    pub fn animate(&self, scale: f64, position: Option<f64>) {
        let resized = self.ivars().scale.replace(scale) != scale;
        if self.ivars().progress.replace(position) != position || resized {
            NSView::setNeedsDisplay(self, true)
        }
    }
}
pub fn mount(owner: &Controller, root: &NSView, solid: bool, d: Demo) -> Retained<Mark> {
    let m = owner.mtm();
    let bounds = root.bounds().size;
    let x = (bounds.width - 56.) / 2.;
    let y = bounds.height - 56.;
    let ui = owner.ui();
    if !solid && !ui.legacy && objc2::available!(macos = 26.0) {
        let lens = NSGlassEffectView::initWithFrame(
            NSGlassEffectView::alloc(m),
            rect(x + 7., y + 7., 42., 42.),
        );
        lens.setCornerRadius(21.);
        lens.setStyle(NSGlassEffectViewStyle::Clear);
        lens.setTintColor(Some(&amber().colorWithAlphaComponent(0.08)));
        root.addSubview(&lens);
    }
    let state = MarkState {
        progress: Cell::default(),
        scale: Cell::new(1.),
        logo: ui.logo.clone(),
        opaque: ui.solid
            || NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency(),
        press: Cell::new(None),
        dragged: Cell::new(false),
    };
    // SAFETY: Mark inherits the NSButton initializer. The main-thread
    // controller implements press: and owns the panel for its lifetime.
    let mark: Retained<Mark> = unsafe {
        let b: Retained<Mark> =
            msg_send![super(Mark::alloc(m).set_ivars(state)),initWithFrame:rect(x,y,56.,56.)];
        b.setTarget(Some(owner));
        b.setAction(Some(sel!(press:)));
        b
    };
    mark.setBordered(false);
    let (tag, help) = if d.phase == Approval {
        (TOGGLE, "Approval pending · Drag to move")
    } else if d.expanded {
        (TOGGLE, "Collapse commands · Drag to move")
    } else if d.phase == Idle {
        (
            QUESTION,
            "Offline sample · Click to play, right-click for commands, drag to move",
        )
    } else if d.phase == Paused {
        (RESUME, "Resume playback")
    } else if d.phase == Error {
        (RETRY, "Retry sample")
    } else {
        (STOP, "Stop playback · Microphone off")
    };
    mark.setTag(tag);
    mark.setEnabled(d.phase != Approval);
    mark.setToolTip(Some(&s(help)));
    mark.setAccessibilityLabel(Some(&s(help)));
    root.addSubview(&mark);
    mark
}

define_class!(
    // SAFETY: Decorative AppKit view, drawing exclusively in drawRect:.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = (f64,f64)]
    struct Wash;
    unsafe impl NSObjectProtocol for Wash {}
    impl Wash {
        #[unsafe(method(drawRect:))]
        fn draw(&self,_:NSRect){
            let size=self.bounds().size;
            let (curve,backing)=*self.ivars();
            let radius=curve-0.6;
            let path=NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                rect(0.6,0.6,size.width-1.2,size.height-1.2),radius,radius);
            let white=NSColor::whiteColor();
            let warm=amber();
            if backing>0. {
                // Resolve dynamic color during drawing, after AppKit has
                // installed this window's effective appearance.
                NSColor::windowBackgroundColor().colorWithAlphaComponent(backing).setFill();
                path.fill();
            }
            let compact=size.height<=motion::HEIGHT;
            let (frost,tint)=if compact{(0.045,0.09)}else{(0.07,0.13)};
            gradient(&path,&white.colorWithAlphaComponent(frost),&warm.colorWithAlphaComponent(tint),-12.);
            white.colorWithAlphaComponent(0.42).setStroke();
            path.setLineWidth(0.85);
            path.stroke();

        }
    }
);

pub fn wash(root: &NSView, radius: f64, backing: f64) {
    // SAFETY: The Wash subclass inherits NSView's frame initializer.
    let v: Retained<Wash> = unsafe {
        msg_send![super(Wash::alloc(root.mtm()).set_ivars((radius,backing))),initWithFrame:root.bounds()]
    };
    v.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    root.addSubview_positioned_relativeTo(&v, NSWindowOrderingMode::Below, None);
}

#[cfg(test)]
mod tests {
    use super::displacement;
    #[test]
    fn cursor_returns_to_origin() {
        assert_eq!(displacement(0.), 0.);
        assert_eq!(displacement(0.5), 1.25);
        assert_eq!(displacement(1.), 0.);
        for i in 0..=100 {
            let p = i as f64 / 100.;
            assert!((0.0..=1.25).contains(&displacement(p)));
            assert!((displacement(p) - displacement(1. - p)).abs() < 1e-10);
        }
    }
}
