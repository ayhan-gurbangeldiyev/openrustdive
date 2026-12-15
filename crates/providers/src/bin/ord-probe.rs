#![forbid(unsafe_code)]
use openrustdive_core::{ports::TextProvider, registry::Provider};
use openrustdive_providers::Probe;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (provider, model) = match args.as_slice() {
        [flag, kind, model] if flag == "--allow-loopback" && kind == "ollama" => {
            (Provider::Ollama, model)
        }
        [flag, kind, model] if flag == "--allow-loopback" && kind == "compatible" => {
            (Provider::Compatible, model)
        }
        _ => {
            eprintln!(
                "ord-probe --allow-loopback <ollama|compatible> <local-model-id>\nOnly use a trusted offline server (127.0.0.1:11434 or :8080). Sends one fixed READY prompt. A server may forward requests or charge you. No fallback."
            );
            std::process::exit(2)
        }
    };
    eprintln!(
        "Consent: one synthetic READY prompt to {provider:?} on loopback. No user content or credentials. Cost unknown."
    );
    match Probe::new(provider, model, true).and_then(|p| p.generate(())) {
        Ok(r) => {
            println!(
                "response_ms={:.3} tokens={:?} exact_ready={}",
                r.elapsed.as_secs_f64() * 1000.,
                r.tokens,
                r.exact
            );
            if !r.exact {
                std::process::exit(1)
            }
        }
        Err(e) => {
            eprintln!("Probe failed: {e:?}. No fallback.");
            std::process::exit(1)
        }
    }
}
