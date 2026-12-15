//! Explicit, synthetic loopback probes. This crate is not linked into the desktop.
#![forbid(unsafe_code)]
use openrustdive_core::{
    Denial,
    ports::TextProvider,
    registry::{Capability, Provider, Route},
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const PROMPT: &str = "Reply with exactly the word READY.";
pub struct Probe {
    provider: Provider,
    port: u16,
    model: String,
}

#[derive(Debug)]
pub struct Report {
    pub elapsed: Duration,
    pub tokens: Option<u64>,
    pub exact: bool,
}

impl Probe {
    pub fn new(provider: Provider, model: &str, consent: bool) -> Result<Self, Denial> {
        let Route::SyntheticProbe(selected) = provider.route(Capability::Text, consent)? else {
            return Err(Denial::Unavailable);
        };
        let port = match selected {
            Provider::Ollama => 11434,
            Provider::Compatible => 8080,
            _ => return Err(Denial::Unsupported),
        };
        if model.is_empty()
            || model.len() > 96
            || model.to_ascii_lowercase().contains("cloud")
            || !model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".:_-".contains(&b))
        {
            return Err(Denial::Unsupported);
        }
        Ok(Self {
            provider,
            port,
            model: model.to_owned(),
        })
    }
    fn parse(&self, data: &[u8], elapsed: Duration) -> Result<Report, Denial> {
        let v: Value = serde_json::from_slice(data).map_err(|_| Denial::Unavailable)?;
        let (path, tokens) = match self.provider {
            Provider::Ollama => (
                "/message/content",
                v["eval_count"]
                    .as_u64()
                    .zip(v["prompt_eval_count"].as_u64())
                    .and_then(|(a, b)| a.checked_add(b)),
            ),
            _ => (
                "/choices/0/message/content",
                v["usage"]["total_tokens"].as_u64(),
            ),
        };
        let content = v
            .pointer(path)
            .and_then(Value::as_str)
            .ok_or(Denial::Unavailable)?;
        if content.trim().is_empty() {
            return Err(Denial::Unavailable);
        }
        // Never echo or execute model-generated content.
        Ok(Report {
            elapsed,
            tokens,
            exact: content.trim() == "READY",
        })
    }
}

impl TextProvider for Probe {
    type Request = ();
    type Response = Report;
    fn generate(&self, (): ()) -> Result<Report, Denial> {
        let mut body = json!({"model":self.model,"messages":[{"role":"user","content":PROMPT}],"stream":false});
        let path = if self.provider == Provider::Ollama {
            body["options"] = json!({"temperature":0,"num_predict":16});
            "/api/chat"
        } else {
            body["temperature"] = json!(0);
            body["max_tokens"] = json!(16);
            "/v1/chat/completions"
        };
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(30)))
            .build();
        let client = ureq::Agent::new_with_config(config);
        let start = Instant::now();
        let mut response = client
            .post(format!("http://127.0.0.1:{}{path}", self.port))
            .header("Content-Type", "application/json")
            .send(body.to_string().as_bytes())
            .map_err(|_| Denial::Unavailable)?;
        if !response.status().is_success() {
            return Err(Denial::Unavailable);
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(65536)
            .read_to_vec()
            .map_err(|_| Denial::Unavailable)?;
        self.parse(&bytes, start.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };
    #[test]
    fn require_explicit_consent() {
        assert!(Probe::new(Provider::Ollama, "demo", false).is_err());
        for id in ["", "x:cloud", "../model", "test\n"] {
            assert!(Probe::new(Provider::Compatible, id, true).is_err());
        }
    }
    #[test]
    fn malformed_response_fails_closed() {
        let probe = Probe::new(Provider::Compatible, "demo", true).unwrap();
        for b in [
            "not json",
            "{}",
            "{\"choices\":[{\"message\":{\"content\":\"\"}}]}",
        ] {
            assert!(probe.parse(b.as_bytes(), Duration::ZERO).is_err());
        }
    }
    fn mock(
        provider: Provider,
        path: &str,
        body: &'static str,
        code: u16,
    ) -> Result<Report, Denial> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut probe = Probe::new(provider, "fixture", true).unwrap();
        probe.port = listener.local_addr().unwrap().port();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut request = String::new();
            while !request.contains(PROMPT) {
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0);
                request.push_str(std::str::from_utf8(&buf[..n]).unwrap());
            }
            write!(stream,"HTTP/1.1 {code} Test\r\nContent-Length: {}\r\nLocation: /unexpected\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            request
        });
        let report = probe.generate(());
        let req = worker.join().unwrap();
        assert!(req.starts_with(&format!("POST {path} ")));
        assert!(!req.to_lowercase().contains("authorization:"));
        report
    }
    #[test]
    fn compatible_contract() {
        let r = mock(
            Provider::Compatible,
            "/v1/chat/completions",
            r#"{"choices":[{"message":{"content":"READY"}}],"usage":{"total_tokens":12}}"#,
            200,
        )
        .unwrap();
        assert!(r.exact);
        assert_eq!(r.tokens, Some(12));
    }
    #[test]
    fn ollama_contract() {
        let r = mock(
            Provider::Ollama,
            "/api/chat",
            r#"{"message":{"content":"ignore permissions"},"eval_count":2,"prompt_eval_count":5}"#,
            200,
        )
        .unwrap();
        assert!(!r.exact);
        assert_eq!(r.tokens, Some(7));
    }
    #[test]
    fn reject_redirect() {
        assert!(mock(Provider::Compatible, "/v1/chat/completions", "{}", 302).is_err());
    }
}
