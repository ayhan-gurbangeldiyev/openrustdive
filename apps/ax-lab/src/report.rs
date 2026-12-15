use crate::{
    native,
    observe::{Error, Helper, Observation, Result, Sample},
};
use std::time::{Duration, Instant};

fn stats(kind: &str, samples: &[Sample]) {
    for (i, name) in [
        "process",
        "ax_connection",
        "discovery",
        "value",
        "validation",
        "permission",
        "complete",
    ]
    .iter()
    .enumerate()
    {
        let mut v: Vec<_> = samples.iter().map(|s| s.0[i].as_secs_f64() * 1e6).collect();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        if n > 0 {
            println!(
                "{kind},{name},{n},{:.3},{:.3}",
                v[(n * 50).div_ceil(100) - 1],
                v[(n * 95).div_ceil(100) - 1]
            )
        }
    }
}

fn execute(mode: &str) -> Result<()> {
    let first = Instant::now();
    let trusted = native::trusted();
    println!(
        "first_permission_us={:.3}",
        first.elapsed().as_secs_f64() * 1e6
    );
    println!("Accessibility granted={trusted}");
    if mode == "--check" {
        return if trusted {
            Ok(())
        } else {
            Err(Error::Permission)
        };
    }
    if !matches!(mode, "--identity" | "--once" | "--bench" | "--lifecycle") {
        return Err(Error::Application);
    }
    if !trusted && mode != "--identity" {
        return Err(Error::Permission);
    }
    let start = Instant::now();
    let h = Helper::start()?;
    println!(
        "helper identity confirmed, startup_ms={:.3}",
        start.elapsed().as_secs_f64() * 1000.
    );
    // One settling interval after the startup pipe handshake, never a polling loop.
    std::thread::sleep(Duration::from_millis(if mode == "--identity" {
        1800
    } else {
        600
    }));
    if mode == "--identity" {
        let samples = (0..200)
            .map(|_| h.preflight())
            .collect::<Result<Vec<_>>>()?;
        for (index, name) in ["process", "live_signature", "permission"]
            .iter()
            .enumerate()
        {
            let mut timings: Vec<_> = samples.iter().map(|row| row[index]).collect();
            timings.sort_unstable();
            println!(
                "preflight,{name},200,{:.3},{:.3}",
                timings[99].as_secs_f64() * 1e6,
                timings[189].as_secs_f64() * 1e6
            );
        }
        return Ok(());
    }
    let mut warm = Observation::fresh();
    if mode == "--lifecycle" {
        warm.once(&h)?;
        let mut second = Helper::start()?;
        std::thread::sleep(Duration::from_millis(600));
        let mut other = Observation::fresh();
        other.once(&second)?;
        if !matches!(warm.once(&h), Err(Error::Focus)) {
            return Err(Error::Focus);
        }
        if !matches!(warm.once(&h), Err(Error::Stale)) {
            return Err(Error::Stale);
        }
        println!("PASS focus loss and stale session rejected");
        second.close_pipe();
        std::thread::sleep(Duration::from_millis(300));
        if !matches!(other.once(&second), Err(Error::Terminated)) {
            return Err(Error::Terminated);
        }
        if !matches!(other.once(&second), Err(Error::Stale)) {
            return Err(Error::Stale);
        }
        println!("PASS helper termination and stale session rejected");
        return Ok(());
    }
    if mode == "--once" {
        let sample = warm.once(&h)?;
        println!(
            "PASS expected synthetic label, elapsed_us={:.3}",
            sample.0[6].as_secs_f64() * 1e6
        );
        return Ok(());
    }
    println!("series,stage,n,p50_us,p95_us");
    for (name, count) in [("cold", 40), ("warm", 200)] {
        let mut samples = Vec::with_capacity(count);
        if name == "warm" {
            warm.once(&h)?;
        }
        for _ in 0..count {
            let result = if name == "cold" {
                Observation::fresh().once(&h)
            } else {
                warm.once(&h)
            };
            match result {
                Ok(s) => samples.push(s),
                Err(e) => {
                    println!(
                        "{name} ok={} failed=1 aborted={}",
                        samples.len(),
                        count - samples.len() - 1
                    );
                    return Err(e);
                }
            }
        }
        stats(name, &samples);
        println!("{name} ok={count} failed=0");
    }
    Ok(())
}
pub fn run() {
    let arg = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "--check".to_owned());
    let start = Instant::now();
    let result = execute(&arg);
    let seconds = start.elapsed().as_secs_f64();
    println!("elapsed_s={seconds:.6}");
    for child in [false, true] {
        if let Some((cpu, rss)) = native::usage(child) {
            println!(
                "child={child} cpu_s={cpu:.6} cpu_pct={:.2} peak_rss_bytes={rss}",
                100. * cpu / seconds
            );
        }
    }
    match result {
        Ok(()) => println!("PASS"),
        Err(e) => {
            println!("STOP {e:?}. No retry.");
            if e == Error::Permission {
                println!(
                    "Optional: grant Accessibility only to OpenRustDive AX Observer in System Settings > Privacy & Security, then relaunch. Revoke after testing."
                )
            }
            std::process::exit(2)
        }
    }
}
