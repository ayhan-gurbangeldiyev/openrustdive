//! Capability matching never falls through to a different vendor or billing source.
use crate::{Denial, Offline};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    Text,
    Vision,
    Planning,
    ToolCalls,
    SpeechRecognition,
    SpeechSynthesis,
    SpeechToSpeech,
    LocalInference,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Available,
    Configured,
    Authenticated,
    Tested,
    Experimental,
    Planned,
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Offline,
    Ollama,
    Compatible,
    Responses,
    GeminiLive,
    Realtime,
    GrokVoice,
}

pub enum Route {
    Fixture(Offline),
    SyntheticProbe(Provider),
}

impl Provider {
    pub fn status(self, capability: Capability) -> Status {
        use Capability::*;
        use Status::*;
        match (self, capability) {
            (Self::Offline, Planning) => Tested,
            (Self::Ollama | Self::Compatible, Text) => Experimental,
            (Self::Realtime | Self::GrokVoice | Self::GeminiLive, SpeechToSpeech | ToolCalls)
            | (Self::Responses, Vision | Text | ToolCalls | Planning) => Planned,
            _ => Unsupported,
        }
    }
    pub fn route(self, capability: Capability, allow_loopback: bool) -> Result<Route, Denial> {
        match self.status(capability) {
            Status::Tested if self == Self::Offline => Ok(Route::Fixture(Offline)),
            Status::Experimental if allow_loopback => Ok(Route::SyntheticProbe(self)),
            _ => Err(Denial::Unavailable),
        }
    }
}
#[test]
fn no_implicit_fallback() {
    assert!(Provider::Ollama.route(Capability::Text, false).is_err());
    assert!(Provider::Responses.route(Capability::Text, true).is_err());
    assert!(
        Provider::Offline
            .route(Capability::LocalInference, true)
            .is_err()
    );
    assert!(matches!(
        Provider::Offline.route(Capability::Planning, false),
        Ok(Route::Fixture(_))
    ));
}
