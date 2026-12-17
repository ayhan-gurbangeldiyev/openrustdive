//! Small local diagnostic log for agent sessions: event types, sizes and
//! outcomes only. Never audio, images, typed text, app names, transcripts or
//! the API key, so a user can share it when reporting a problem.
use openrustdive_agent::{Action, Call};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 256 * 1024;

fn path() -> Option<PathBuf> {
    // Unit tests must not write to the user's log.
    if cfg!(test) {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/OpenRustDive/agent.log"))
}

/// Append one line. Logging problems never affect the session.
pub fn line(text: &str) {
    let Some(path) = path() else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let full = fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES);
    let mut options = fs::OpenOptions::new();
    options.create(true).mode(0o600);
    if full {
        options.write(true).truncate(true);
    } else {
        options.append(true);
    }
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    if let Ok(mut file) = options.open(path) {
        let _ = writeln!(file, "{ms} {text}");
    }
}

/// A call without its private content.
pub fn call(call: &Call) -> String {
    match &call.action {
        Ok(Action::TypeText(text)) => format!("type_text chars={}", text.chars().count()),
        Ok(Action::PressKey(..)) => "press_key".into(),
        Ok(Action::OpenApp(_)) => "open_app".into(),
        Ok(Action::Click { x, y, .. }) => format!("click x={x} y={y}"),
        Ok(Action::Scroll { x, y, amount }) => format!("scroll x={x} y={y} amount={amount}"),
        Err(why) => format!("invalid call: {}", why.message()),
    }
}

/// Known field names of a server message, or `None` for routine audio,
/// transcript and usage traffic.
pub fn server(value: &Value) -> Option<String> {
    let mut seen: Vec<&str> = ["toolCall", "toolCallCancellation", "goAway", "error"]
        .into_iter()
        .filter(|key| value.get(key).is_some())
        .collect();
    let content = &value["serverContent"];
    seen.extend(
        ["turnComplete", "interrupted"]
            .into_iter()
            .filter(|key| content[key] == true),
    );
    (!seen.is_empty()).then(|| seen.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrustdive_agent::parse_tool_call;
    use serde_json::json;

    #[test]
    fn private_content_stays_out() {
        let message = json!({"toolCall": {"functionCalls": [
            {"id": "1", "name": "type_text", "args": {"text": "gizli"}},
            {"id": "2", "name": "open_app", "args": {"name": "Notes"}},
            {"id": "3", "name": "press_key", "args": {"key": "a"}},
            {"id": "4", "name": "secret-name", "args": {}}
        ]}});
        let lines: Vec<_> = parse_tool_call(&message)
            .unwrap()
            .iter()
            .map(call)
            .collect();
        assert_eq!(
            lines,
            [
                "type_text chars=5",
                "open_app",
                "press_key",
                "invalid call: unknown tool"
            ]
        );
        assert_eq!(server(&message).as_deref(), Some("toolCall"));
        let speech = json!({"serverContent": {"outputTranscription": {"text": "gizli"}}});
        assert_eq!(server(&speech), None);
    }
}
