//! Gemini 4 Live standard paid rates checked 2026-12-15.
//! An estimate for one final usage record per turn, never Google billing data.
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const MODEL: &str = "models/gemini-4-live";
pub fn setup() -> Value {
    json!({"setup":{"model":MODEL,"generationConfig":{"responseModalities":["AUDIO"]}}})
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub text_in: u64,
    pub audio_in: u64,
    pub visual_in: u64,
    pub text_out: u64,
    pub audio_out: u64,
    pub thoughts: u64,
}
impl Usage {
    // USD per billionth of a dollar per token. No floating-point accumulation.
    pub fn nanos(self) -> u128 {
        u128::from(self.text_in) * 750
            + u128::from(self.audio_in) * 3000
            + u128::from(self.visual_in) * 1000
            + (u128::from(self.text_out) + u128::from(self.thoughts)) * 4500
            + u128::from(self.audio_out) * 12000
    }
    fn parse(m: &Value) -> Option<Self> {
        let count = |key: &str| m.get(key).map_or(Some(0), Value::as_u64);
        if count("cachedContentTokenCount")? != 0
            || count("toolUsePromptTokenCount")? != 0
            || ["cacheTokensDetails", "toolUsePromptTokensDetails"]
                .iter()
                .any(|k| {
                    m.get(k)
                        .is_some_and(|d| !d.as_array().is_some_and(Vec::is_empty))
                })
        {
            return None;
        }
        let mut u = Self {
            thoughts: count("thoughtsTokenCount")?,
            ..Self::default()
        };
        for (side, details, total) in [
            (false, "promptTokensDetails", "promptTokenCount"),
            (true, "responseTokensDetails", "responseTokenCount"),
        ] {
            let mut sum = 0_u64;
            if let Some(entries) = m.get(details) {
                for row in entries.as_array()? {
                    let n = row.get("tokenCount")?.as_u64()?;
                    let dst = match (side, row.get("modality")?.as_str()?) {
                        (false, "TEXT") => &mut u.text_in,
                        (false, "AUDIO") => &mut u.audio_in,
                        (false, "VIDEO" | "IMAGE") => &mut u.visual_in,
                        (true, "TEXT") => &mut u.text_out,
                        (true, "AUDIO") => &mut u.audio_out,
                        _ => return None,
                    };
                    *dst = dst.checked_add(n)?;
                    sum = sum.checked_add(n)?;
                }
            }
            if sum != count(total)? {
                return None;
            }
        }
        let total = count("promptTokenCount")?
            .checked_add(count("responseTokenCount")?)?
            .checked_add(u.thoughts)?;
        (m.get("totalTokenCount")?.as_u64()? == total).then_some(u)
    }
}

// One per-connection ledger. A turn ID is assigned by the adapter, not by
// the remote model. An incomplete turn makes the session estimate unknown.
#[derive(Default)]
pub struct Ledger(BTreeMap<u64, Option<Usage>>);
impl Ledger {
    pub fn final_turn(&mut self, id: u64, frame: &Value) {
        let record = frame.get("usageMetadata").and_then(Usage::parse);
        self.0
            .entry(id)
            .and_modify(|prior| {
                if *prior != record {
                    *prior = None
                }
            })
            .or_insert(record);
    }
    pub fn estimate(&self) -> Option<u128> {
        self.0
            .values()
            .try_fold(0_u128, |sum, u| sum.checked_add(u.as_ref()?.nanos()))
    }
}
pub fn usd(n: Option<u128>) -> String {
    match n {
        None => "Pending".into(),
        Some(0) => "$0.00".into(),
        Some(n) if n < 10_000 => "< $0.00001".into(),
        Some(n) => format!("${}.{:05}", n / 1_000_000_000, n % 1_000_000_000 / 10_000),
    }
}
// The calculator reuses the same parser as the future socket adapter.
pub fn example(audio_in: u32, audio_out: u32) -> Ledger {
    let mut ledger = Ledger::default();
    ledger.final_turn(
        1,
        &json!({"usageMetadata":{
            "promptTokenCount":audio_in,"responseTokenCount":audio_out,
            "totalTokenCount":u64::from(audio_in)+u64::from(audio_out),
            "promptTokensDetails":[{"modality":"AUDIO","tokenCount":audio_in}],
            "responseTokensDetails":[{"modality":"AUDIO","tokenCount":audio_out}]
        }}),
    );
    ledger
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_rates() {
        assert_eq!(example(1500, 750).estimate(), Some(13_500_000));
        assert_eq!(usd(example(1500, 750).estimate()), "$0.01350");
        assert_eq!(usd(Some(750)), "< $0.00001");
        assert_eq!(usd(None), "Pending");
    }
    #[test]
    fn mixed_turn_and_duplicate() {
        let frame = json!({"usageMetadata":{"promptTokenCount":9,"responseTokenCount":3,
            "thoughtsTokenCount":2,"totalTokenCount":14,
            "promptTokensDetails":[{"modality":"TEXT","tokenCount":2},{"modality":"AUDIO","tokenCount":3},{"modality":"VIDEO","tokenCount":4}],
            "responseTokensDetails":[{"modality":"TEXT","tokenCount":1},{"modality":"AUDIO","tokenCount":2}]}});
        let mut ledger = Ledger::default();
        ledger.final_turn(1, &frame);
        ledger.final_turn(1, &frame);
        assert_eq!(ledger.estimate(), Some(52_000));
        ledger.final_turn(2, &frame);
        assert_eq!(ledger.estimate(), Some(104_000));
        ledger.final_turn(2, &json!({"usageMetadata":{"totalTokenCount":0}}));
        assert_eq!(ledger.estimate(), None);
    }
    #[test]
    fn incomplete_or_unsupported_stays_unknown() {
        for bad in [
            json!({}),
            json!({"totalTokenCount":10,"promptTokenCount":10}),
            json!({"totalTokenCount":0,"cachedContentTokenCount":1}),
            json!({"totalTokenCount":-1}),
            json!({"totalTokenCount":0,"toolUsePromptTokenCount":7}),
            json!({"totalTokenCount":1,"promptTokenCount":1,"promptTokensDetails":[{"modality":"OTHER","tokenCount":1}]}),
        ] {
            let mut l = example(1, 1);
            l.final_turn(2, &json!({"usageMetadata":bad}));
            assert_eq!(l.estimate(), None);
        }
    }
    #[test]
    fn no_secrets_in_setup() {
        assert_eq!(
            setup(),
            json!({"setup":{"model":"models/gemini-4-live","generationConfig":{"responseModalities":["AUDIO"]}}})
        );
    }
}
