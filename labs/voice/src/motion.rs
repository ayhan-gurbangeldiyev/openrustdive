//! One line of type and one glass surface. Only the line's width changes
//! while words arrive. The panel itself stays fixed throughout the utterance.
use super::*;

pub const CANVAS: f64 = 248.;
pub const HEIGHT: f64 = 28.;
const SETTLE: f64 = 0.22;
const EXIT: f64 = 0.18;
pub const ACTION_DURATION: f64 = 1.50;

fn unit(t: f64) -> f64 {
    t.clamp(0., 1.)
}
fn ease(t: f64) -> f64 {
    1. - (1. - unit(t)).powi(3)
}
fn smooth(t: f64) -> f64 {
    let t = unit(t);
    t * t * (3. - 2. * t)
}

// The synthetic voice and the emblem share a single envelope. Varying
// bar detail never moves the panel, the text baseline or the hit target.
pub fn level(t: f64) -> f64 {
    let syllables = 0.5 + 0.34 * (t * 12.3 - 1.2).sin() + 0.16 * (t * 7.1 + 0.4).sin();
    smooth(syllables)
}
fn pulse(t: f64, duration: f64) -> f64 {
    let gain = smooth(t / 0.18) * smooth((duration - t) / 0.22);
    1. + 0.03 * gain * level(t)
}

pub struct Capsule {
    state: Demo,
    shell: Retained<NSView>,
    body: Retained<NSView>,
    clip: Retained<NSView>,
    text: Retained<NSTextField>,
    text_alpha: f64,
    wave: Option<Retained<Wave>>,
    mark: Retained<amber::Mark>,
    pending: Cell<bool>,
    caption: Cell<&'static str>,
    start: Cell<f64>,
    from: Cell<f64>,
    to: Cell<f64>,
    entering: bool,
}

impl Capsule {
    pub fn new(
        owner: &Controller,
        outer: &NSView,
        mark: Retained<amber::Mark>,
        solid: bool,
        state: Demo,
        previous: Option<(f64, &'static str)>,
    ) -> Self {
        let m = owner.mtm();
        let body = view(m, CANVAS, HEIGHT);
        let canvas = Canvas { root: &body, owner };

        let clip = view(m, CANVAS, HEIGHT);
        clip.setClipsToBounds(true);
        body.addSubview(&clip);
        let text = Canvas { root: &clip, owner }.label("", 0., 5., CANVAS, 12.5, 0.18);
        // Keep a complete word on the glass while changing between phases.
        if let Some((_, old)) = previous {
            text.setStringValue(&s(old));
            text.sizeToFit();
            let size = text.frame().size;
            text.setFrameOrigin(NSPoint::new(-2., ((HEIGHT - size.height) / 2.).round()));
        }
        let contrast = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        let text_alpha = if contrast || solid && !owner.ui().export {
            1.
        } else {
            0.92
        };
        if state.phase == Error {
            text.setTextColor(Some(&NSColor::systemRedColor()))
        }
        let wave = if state.phase.voice() {
            // SAFETY: Wave uses the designated NSView frame initializer.
            let wave: Retained<Wave> = unsafe {
                msg_send![super(Wave::alloc(m).set_ivars(Signal::default())),initWithFrame:rect(0.,5.,18.,18.)]
            };
            wave.ivars().reply.set(state.phase == Speaking);
            body.addSubview(&wave);
            Some(wave)
        } else {
            None
        };
        let shell = surface(&canvas, HEIGHT / 2., solid, owner.ui().legacy);
        shell.setToolTip(Some(&s("Scripted sample · Microphone off")));
        shell.setAccessibilityLabel(Some(&s(&format!(
            "{} · Offline preview",
            state.phase.title()
        ))));
        outer.addSubview(&shell);
        let this = Self {
            state,
            shell,
            body,
            clip,
            text,
            text_alpha,
            mark,
            wave,
            pending: Cell::new(false),
            caption: Cell::new(""),
            start: Cell::default(),
            from: Cell::new(previous.map_or(100., |p| p.0)),
            to: Cell::new(previous.map_or(100., |p| p.0)),
            entering: previous.is_none(),
        };
        this.shell.setFrame(rect(0., 0., this.from.get(), HEIGHT));
        this
    }

    pub fn last_caption(&self) -> &'static str {
        self.caption.get()
    }
    pub fn width(&self) -> f64 {
        self.shell.frame().size.width
    }

    // Returns true while a subsequent frame is needed. No polling on still
    // captions or after the cursor returns.
    pub fn sample(&self, t: f64, animated: bool) -> bool {
        let phase = self.state.phase;
        let caption = self.state.caption(if animated { t } else { 10. });
        let old = self.caption.replace(caption);
        let changed = old != caption;
        let voice = self.wave.is_some();
        let margin = if voice { 11. } else { 13. };
        let trailing = if voice { 34. } else { margin };
        if changed {
            self.from.set(self.width());
            // Measure once per phrase. Keep the previous words in place until
            // the next complete phrase fits without trimming a glyph.
            let ruler = NSTextField::labelWithString(&s(caption), self.text.mtm());
            ruler.setFont(self.text.font().as_deref());
            ruler.sizeToFit();
            let size = ruler.frame().size;
            self.pending.set(true);
            let target = (size.width - 4. + margin + trailing)
                .ceil()
                .clamp(78., CANVAS);
            // Leave enough room for the previous phase before the wave enters.
            if old.is_empty() && voice && !self.entering {
                let min = (self.text.frame().size.width - 4. + margin + trailing).ceil();
                self.from.set(self.from.get().max(min.min(target)));
            }
            self.to.set(target);
            self.start.set(t);
        }
        let age = t - self.start.get();
        let p = if animated { ease(age / SETTLE) } else { 1. };
        let width = self.from.get() + (self.to.get() - self.from.get()) * p;
        let w = (width * 2.).round() / 2.;
        let entrance = if animated && self.entering {
            ease(t / 0.17)
        } else {
            1.
        };
        let mut alpha = entrance;
        if animated
            && phase == Speaking
            && let Some((end, _)) = self.state.timed()
        {
            alpha *= 1. - unit((t - end + EXIT) / EXIT).powi(2);
        }
        let reveal = self.pending.get() && w >= self.to.get() - 1.;
        if reveal {
            self.text.setStringValue(&s(caption));
            self.text.sizeToFit();
            let size = self.text.frame().size;
            self.text
                .setFrameOrigin(NSPoint::new(-2., ((HEIGHT - size.height) / 2.).round()));
            self.pending.set(false);
        }
        if changed
            || reveal
            || (self.width() - w).abs() > 0.01
            || entrance < 1.
            || self.shell.frame().origin.y != 0.
        {
            self.shell
                .setFrame(rect((CANVAS - w) / 2., (1. - entrance) * 3., w, HEIGHT));
            self.body.setFrameSize(NSSize::new(w, HEIGHT));
            self.clip
                .setFrame(rect(margin, 0., w - margin - trailing + 2., HEIGHT));
            if let Some(wave) = &self.wave {
                wave.setFrameOrigin(NSPoint::new(w - 28., 5.))
            }
            if !voice {
                let span = self.text.frame().size.width;
                self.text.setFrameOrigin(NSPoint::new(
                    (w - span) / 2. - margin,
                    self.text.frame().origin.y,
                ));
            }
        }
        if (self.shell.alphaValue() - alpha).abs() > 0.0001 {
            self.shell.setAlphaValue(alpha)
        }
        if animated && age < SETTLE {
            let opacity = if self.pending.get() {
                1.
            } else {
                0.66 + 0.34 * ease(age / SETTLE)
            };
            self.text.setAlphaValue(opacity * self.text_alpha);
        } else if self.text.alphaValue() != self.text_alpha {
            self.text.setAlphaValue(self.text_alpha)
        }
        if let Some(wave) = &self.wave {
            wave.ivars().time.set(if animated { t } else { 0. });
            wave.setNeedsDisplay(true);
        }
        let scale = if animated && phase == Listening {
            pulse(t, self.state.timed().expect("listening has a duration").0)
        } else {
            1.
        };
        let acting = animated && phase == Acting && t < ACTION_DURATION;
        let progress = acting.then(|| smooth(t / ACTION_DURATION));
        self.mark.animate(scale, progress);
        animated && (voice || age < SETTLE || acting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_returns_before_each_action_ends() {
        for question in [false, true] {
            let mut demo = Demo::default();
            if question {
                demo.apply(Event::Question);
                demo.apply(Event::Advance);
                demo.apply(Event::Advance);
            } else {
                demo.apply(Event::Scene(Acting));
            }
            assert_eq!(demo.phase, Acting);
            assert!(demo.timed().unwrap().0 > ACTION_DURATION);
        }
    }
    #[test]
    fn pulse_is_subtle_and_returns_to_rest() {
        for duration in [3.6, 3.8] {
            assert_eq!(pulse(0., duration), 1.);
            assert_eq!(pulse(duration, duration), 1.);
            let mut peak = 1_f64;
            for n in 0..240 {
                let t = n as f64 / 60.;
                let scale = pulse(t, duration);
                assert!((1.0..=1.03).contains(&scale));
                assert!((0.0..=1.0).contains(&level(t)));
                if t > 0.2 && t < 3.3 {
                    assert!(((scale - 1.) / 0.03 - level(t)).abs() < 1e-8);
                }
                peak = peak.max(scale);
            }
            assert!(peak > 1.028);
        }
    }
    #[test]
    fn curves_are_bounded_monotone_and_finish() {
        for curve in [smooth, ease] {
            assert_eq!(curve(-0.1), 0.);
            for i in 0..100 {
                assert!(curve(i as f64 / 100.) <= curve((i + 1) as f64 / 100.));
            }
            assert_eq!(curve(1.1), 1.);
        }
    }
}
