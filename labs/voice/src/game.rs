//! A five-cell voice game. No access to AppKit, devices, files or the network.
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

#[derive(Default)]
pub struct Trail {
    fragment: Zeroizing<String>,
    invalid: bool,
    pub position: usize,
}
impl Trail {
    pub fn receive(&mut self, content: &Value) {
        if content["interrupted"] == true {
            self.reset_input();
            return;
        }
        let part = &content["inputTranscription"];
        if let Some(text) = part["text"].as_str() {
            if text.len() + self.fragment.len() > 48 {
                self.invalid = true;
            } else if !self.invalid {
                self.fragment.push_str(text);
            }
        }
        if part["finished"] == true || content["turnComplete"] == true {
            if !self.invalid {
                let word = self
                    .fragment
                    .trim()
                    .trim_end_matches(['.', ',', '!', '?'])
                    .trim();
                self.position = match word {
                    "Right" | "right" | "RIGHT" | "Sağ" | "sağ" | "SAĞ" => {
                        (self.position + 1).min(4)
                    }
                    "Left" | "left" | "LEFT" | "Sol" | "sol" | "SOL" => {
                        self.position.saturating_sub(1)
                    }
                    "Reset" | "reset" | "RESET" | "Başa" | "başa" | "BAŞA" => 0,
                    _ => self.position,
                };
            }
            self.reset_input();
        }
    }
    fn reset_input(&mut self) {
        self.fragment.zeroize();
        self.invalid = false;
    }
    pub fn display(&self) -> &'static str {
        if !crate::language::turkish() {
            return [
                "●   ○   ○   ○   ★      Say right or left",
                "○   ●   ○   ○   ★      Say right or left",
                "○   ○   ●   ○   ★      Say right or left",
                "○   ○   ○   ●   ★      Say right or left",
                "○   ○   ○   ○   ★      You won! Say reset",
            ][self.position];
        }
        [
            "●   ○   ○   ○   ★      Sağ veya sol de",
            "○   ●   ○   ○   ★      Sağ veya sol de",
            "○   ○   ●   ○   ★      Sağ veya sol de",
            "○   ○   ○   ●   ★      Sağ veya sol de",
            "○   ○   ○   ○   ★      Kazandın! Başa de",
        ][self.position]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_complete_single_moves() {
        let mut g = Trail::default();
        g.receive(&json!({"inputTranscription":{"text":"Sa"}}));
        assert_eq!(g.position, 0);
        g.receive(&json!({"inputTranscription":{"text":"ğ.","finished":true}}));
        g.receive(&json!({"turnComplete":true}));
        assert_eq!(g.position, 1);
        for text in ["sağ tıkla", "sol sağ", "uygulama aç"] {
            g.receive(&json!({"inputTranscription":{"text":text,"finished":true}}));
        }
        g.receive(&json!({"inputTranscription":{"text":"sol"}}));
        g.receive(&json!({"interrupted":true}));
        g.receive(&json!({"turnComplete":true}));
        assert_eq!(g.position, 1);
        for _ in 0..8 {
            g.receive(&json!({"inputTranscription":{"text":"sağ"},"turnComplete":true}));
        }
        assert_eq!(g.position, 4);
        g.receive(&json!({"inputTranscription":{"text":"başa"},"turnComplete":true}));
        assert_eq!(g.position, 0);
    }
}
