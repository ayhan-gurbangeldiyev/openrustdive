//! Pure presentation state. No tasks, grants, credentials or provider handles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Thinking,
    Speaking,
    Acting,
    Approval,
    Paused,
    Error,
    Disconnected,
}
use Phase::*;

pub const SCENES: [Phase; 9] = [
    Idle,
    Listening,
    Thinking,
    Speaking,
    Acting,
    Approval,
    Paused,
    Error,
    Disconnected,
];

impl Phase {
    pub fn title(self) -> &'static str {
        match self {
            Idle => "Idle",
            Listening => "Listening",
            Thinking => "Thinking",
            Speaking => "Speaking",
            Acting => "Acting",
            Approval => "Approval Required",
            Paused => "Paused",
            Error => "Error",
            Disconnected => "Disconnected",
        }
    }
    pub fn timed(self) -> Option<(f64, Self)> {
        match self {
            Listening => Some((3.6, Thinking)),
            Thinking => Some((2., Approval)),
            Acting => Some((1.6, Speaking)),
            Speaking => Some((3.2, Idle)),
            _ => None,
        }
    }
    pub fn voice(self) -> bool {
        matches!(self, Listening | Speaking)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Demo {
    pub phase: Phase,
    pub expanded: bool,
    pub reopen: bool,
    pub question: bool,
    resume: Option<Phase>,
}

#[derive(Clone, Copy)]
pub enum Event {
    Question,
    Play(bool),
    Pause,
    Resume,
    Preview,
    Stop,
    Toggle,
    Advance,
    Scene(Phase),
}

impl Demo {
    pub fn apply(&mut self, event: Event) {
        use Event::*;
        let next = match event {
            Stop | Scene(Idle) => {
                *self = Self::default();
                return;
            }
            Toggle => {
                if self.phase != Approval {
                    self.expanded = !self.expanded;
                }
                return;
            }
            Question if self.phase == Idle => {
                *self = Self {
                    question: true,
                    ..Self::default()
                };
                Listening
            }
            Play(reopen) if matches!(self.phase, Idle | Error) => {
                self.question = false;
                self.reopen = reopen;
                self.expanded = false;
                Listening
            }
            Pause if self.phase.timed().is_some() => {
                self.resume = Some(self.phase);
                Paused
            }
            Resume if self.phase == Paused => self.resume.take().unwrap_or(Listening),
            Preview if self.phase == Approval => {
                self.expanded = false;
                Acting
            }
            Advance => match self.timed() {
                Some((_, Idle)) => {
                    *self = Self::default();
                    return;
                }
                Some((_, p)) => p,
                None => return,
            },
            Scene(p) => {
                *self = Self::default();
                p
            }
            _ => return,
        };
        self.phase = next;

        if next == Approval {
            self.expanded = true
        }
    }

    pub fn timed(self) -> Option<(f64, Phase)> {
        // A separate, read-only scripted question. Neither of the change
        // proposals may cross the approval state on a timer.
        if self.question {
            match self.phase {
                Listening => Some((3.8, Thinking)),
                Thinking => Some((1.05, Acting)),
                Acting => Acting.timed(),
                Speaking => Some((2.4, Idle)),
                _ => None,
            }
        } else {
            self.phase.timed()
        }
    }

    pub fn caption(self, t: f64) -> &'static str {
        match self.phase {
            Listening if t < 1.1 => "Listening",
            Listening if self.question && t < 1.83 => "What is twelve",
            Listening if self.question && t < 2.49 => "What is twelve times",
            Listening if t < 1.83 => {
                if self.reopen {
                    "Reopen the"
                } else {
                    "Complete the"
                }
            }
            Listening if t < 2.49 => {
                if self.reopen {
                    "Reopen the sample"
                } else {
                    "Complete the sample"
                }
            }
            Listening => self.command(),
            Acting if self.question => "Calculating",
            Speaking => self.subtitle(),
            _ => self.phase.title(),
        }
    }

    pub fn command(self) -> &'static str {
        if self.question {
            "What is twelve times seven?"
        } else if self.reopen {
            "Reopen the sample task"
        } else {
            "Complete the sample task"
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self.phase {
            Idle => "Offline preview",
            Listening | Thinking | Paused => self.command(),
            Acting if self.question => "12 × 7",
            Approval | Acting if self.reopen => "Sample task · Done → Open",
            Approval | Acting => "Sample task · Open → Done",
            Speaking if self.question => "Eighty-four.",
            Speaking if self.reopen => "The task would be open.",
            Speaking => "The task would be done.",
            Error => "Couldn’t read the sample.",
            Disconnected => "Preview unavailable.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Event::*, *};
    #[test]
    fn question_returns_to_idle_without_a_grant() {
        let mut d = Demo::default();
        d.apply(Question);
        for phase in [Listening, Thinking, Acting, Speaking] {
            assert_eq!(d.phase, phase);
            assert!(d.question && !d.expanded);
            assert!(d.timed().is_some());
            d.apply(Advance);
        }
        assert_eq!(d.phase, Idle);
        assert!(!d.question);
        d.apply(Play(false));
        d.apply(Advance);
        d.apply(Advance);
        assert_eq!(d.phase, Approval);
        assert!(d.timed().is_none());
    }

    #[test]
    fn captions_grow_and_keep_the_selected_intent() {
        for e in [Question, Play(true), Play(false)] {
            let mut d = Demo::default();
            d.apply(e);
            let mut last = 0;
            for t in [0., 1.2, 2., 2.6] {
                let len = d.caption(t).len();
                assert!(len > last);
                last = len;
            }
            assert_eq!(d.caption(3.), d.command());
        }
    }

    #[test]
    fn explicit_preview_only() {
        let mut d = Demo::default();
        for e in [
            Play(true),
            Advance,
            Advance,
            Advance,
            Resume,
            Toggle,
            Play(false),
        ] {
            d.apply(e)
        }
        assert!(d.expanded && d.reopen);
        assert_eq!(d.phase, Approval);
        d.apply(Preview);
        assert_eq!(d.phase, Acting);
        d.apply(Advance);
        d.apply(Preview);
        assert_eq!(d.phase, Speaking);
        d.apply(Advance);
        assert_eq!(d.phase, Idle);
    }
    #[test]
    fn stop_clears_every_scene() {
        for scene in SCENES {
            let mut d = Demo::default();
            for e in [Scene(scene), Stop, Advance, Resume, Preview] {
                d.apply(e)
            }
            assert_eq!(d.phase, Idle);
            assert!(!d.expanded);
        }
    }
    #[test]
    fn pause_freezes_each_timed_step() {
        for scene in SCENES.into_iter().filter(|s| s.timed().is_some()) {
            let mut d = Demo::default();
            for e in [Scene(scene), Pause, Advance] {
                d.apply(e)
            }
            assert_eq!(d.phase, Paused);
            d.apply(Resume);
            assert_eq!(d.phase, scene);
        }
    }
}
