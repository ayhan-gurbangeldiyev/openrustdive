//! Real Core Audio output clock, deterministic synthetic source, silent hardware output.
use super::*;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

#[test]
#[ignore = "Uses the default Mac output device. No microphone, network or recording."]
fn device_jitter() {
    let device = cpal::default_host().default_output_device().unwrap();
    let config = device.default_output_config().unwrap();
    assert_eq!(config.sample_format(), cpal::SampleFormat::F32);
    let channels = config.channels() as usize;
    let rate = config.sample_rate().0;
    assert!(rate >= 24000);
    println!("rate={rate},channels={channels}");
    println!("reserve_ms,trial,first_callback_us,internal_gap_us,frames");
    for target in [0, RESERVE] {
        let (tx, rx) = mpsc::channel(16);
        let mut player = Player::new(rx);
        player.target = target;
        let shared = Arc::new(Shared::default());
        let state = shared.clone();
        let failed = Arc::new(AtomicBool::new(false));
        let err = failed.clone();
        let (results, measurements) = std::sync::mpsc::sync_channel(128);
        let stream = device
            .build_output_stream(
                &config.config(),
                move |out: &mut [f32], _| {
                    let now = Instant::now();
                    player.render(out, channels, rate, &state);
                    let mut count = 0;
                    let mut offset = 0;
                    for (i, frame) in out.chunks_exact(channels).enumerate() {
                        if frame[0] != 0. {
                            if count == 0 {
                                offset = i;
                            }
                            count += 1;
                        }
                    }
                    let len = out.len() / channels;
                    out.fill(0.);
                    if results.try_send((now, len, offset, count)).is_err() {
                        state.failed.store(true, Ordering::Release);
                    }
                },
                move |_| err.store(true, Ordering::Release),
                None,
            )
            .unwrap();
        stream.play().unwrap();
        measurements.recv_timeout(Duration::from_secs(3)).unwrap();
        for trial in 1..=30 {
            shared.epoch.fetch_add(1, Ordering::AcqRel);
            shared.speaking.store(true, Ordering::Release);
            while measurements.try_recv().is_ok() {}
            let start = Instant::now();
            for ms in [0, 40, 40, 80, 80, 100] {
                std::thread::sleep(Duration::from_millis(ms).saturating_sub(start.elapsed()));
                tx.try_send((trial, vec![1024; 480])).unwrap();
            }
            shared.speaking.store(false, Ordering::Release);
            let (mut pos, mut total, mut first, mut delay) = (0, 0, 0, 0);
            let expected = rate as usize * 120 / 1000;
            while total < expected {
                assert!(start.elapsed() < Duration::from_secs(1));
                let (now, len, offset, count) = measurements
                    .recv_timeout(Duration::from_millis(500))
                    .unwrap();
                if count > 0 {
                    if total == 0 {
                        first = pos + offset;
                        delay = now.saturating_duration_since(start).as_micros();
                    }
                    total += count;
                    if total == expected {
                        let gaps = pos + offset + count - first - total;
                        println!(
                            "{},{trial},{delay},{},{total}",
                            target / 24,
                            gaps * 1000000 / rate as usize
                        );
                    }
                }
                pos += len;
            }
            assert_eq!(total, expected);
            assert!(!failed.load(Ordering::Acquire) && !shared.failed.load(Ordering::Acquire));
        }
        drop(stream);
    }
}
