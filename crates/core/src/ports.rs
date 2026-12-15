//! Provisional platform boundaries. No permission or provider is granted by these traits.
//! Buffer owners must discard frames at session end. Implementations are future work.
use crate::Denial;
pub use crate::{Accessibility, ActionExecutor, SafetyPolicy};

pub trait ScreenCapture {
    type SelectedWindow;
    type Frame;
    fn snapshot(&mut self, window: &Self::SelectedWindow) -> Result<Self::Frame, Denial>;
}
pub trait InputController {
    fn cancel_and_release(&mut self);
}
pub trait AudioCapture {
    fn read_mono(&mut self, samples: &mut [f32]) -> Result<usize, Denial>;
    fn stop(&mut self);
}
pub trait AudioPlayback {
    fn play_mono(&mut self, samples: &[f32]) -> Result<(), Denial>;
    fn interrupt(&mut self);
}
pub trait TextProvider {
    type Request;
    type Response;
    fn generate(&self, request: Self::Request) -> Result<Self::Response, Denial>;
}
pub trait VisionProvider {
    type RedactedFrame;
    fn describe(&self, frame: &Self::RedactedFrame) -> Result<String, Denial>;
}
pub trait RealtimeProvider {
    type Event;
    fn push_audio(&mut self, samples: &[f32]) -> Result<(), Denial>;
    fn poll_event(&mut self) -> Result<Option<Self::Event>, Denial>;
    fn cancel(&mut self);
}
pub trait SpeechToText {
    fn transcribe(&self, samples: &[f32], hz: u32) -> Result<String, Denial>;
}
pub trait TextToSpeech {
    fn synthesize(&self, text: &str, hz: u32) -> Result<Vec<f32>, Denial>;
}
pub trait CredentialStore {
    type Handle;
    fn authorize(&self, provider: crate::registry::Provider) -> Result<Self::Handle, Denial>;
    fn revoke(&mut self, handle: Self::Handle) -> Result<(), Denial>;
}
