# Device measurements and next steps

## Playback on Apple Silicon

Run from labs/voice on an idle Mac with the same default output route.

```sh
cargo test --release --locked device_jitter -- --ignored --nocapture
```

[Raw results](device-jitter.csv) from 15 December 2026. The output device clock ran at 48 kHz, stereo. The release test fed six 20 ms synthetic packets at nominal offsets 0, 40, 40, 80, 80 and 100 ms. It counted gaps in rendered samples and then zeroed the output before returning it to Core Audio. No real speech, microphone, model, or capture of system audio. The test compares two settings of the same resampler in sequential batches. Percentiles use nearest rank.

| Reserve | Complete trials | First callback p50 / p95 | Trials with internal gaps | Internal silence p50 / p95 |
| --- | ---: | ---: | ---: | ---: |
| 0 ms | 30/30 | 10.604 / 10.651 ms | 30 | 22.666 / 22.666 ms |
| 60 ms | 30/30 | 53.124 / 53.270 ms | 0 | 0 / 0 ms |

The first callback is measured from the start of the packet schedule to entry into the first callback that produced nonzero samples. Each trial produced 5760 frames. The reserve costs 42.520 ms at the median on this trace. Keep it pending real speech comparisons. No claim about acoustic latency, echo, Bluetooth, server delay or long network outages follows from these numbers. Recheck with headphones and speakers separately, then compare interruptions and time from end of speech to first audible reply using consented test speech.

## Private window experiment

The optional Rust executable requires macOS 14.4 or newer. It runs separately from the assistant. It uses [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit) current-process discovery, filters on the fixture window number and owning process ID and takes two window-only samples. It classifies the center pixel, rejects unexpected results, and discards the image. Only fixed phrases can reach local speech synthesis. No files, titles of other windows, full displays, remote uploads or OS control. Do not grant screen recording privileges to the terminal to work around failures.

```sh
cargo run --locked --features window-lab --bin window-lab
cargo run --locked --features window-lab --bin window-lab -- --speak-tr
```

Use `--speak` for English. On the test Mac the first run returned amber then blue in 198.533 and 39.050 ms respectively. A separate Turkish speech run returned 103.703 and 66.899 ms and both local speech processes exited successfully. Each interval starts after the fixture redraw wait and ends before speech. Two runs are functional checks only. No arbitrary application understanding or conversational vision is implemented.

## Independent implementation review

Read-only source inspection. No code from these projects was imported or run.

| Project | Implementation evidence | Decision for OpenRustDive |
| --- | --- | --- |
| [Freefall](https://github.com/walidboulanouar/freefall/blob/b7c4e74e01dfbff73b18c0a7185dc4fdb071622b/src/freefall/live/agent.py) | Live multimodal backend, action gate and AX target resolution. Its [planner](https://github.com/walidboulanouar/freefall/blob/b7c4e74e01dfbff73b18c0a7185dc4fdb071622b/src/freefall/brain/loop.py) streams complete commands to one dispatcher. | Separate cancellable perception and planning from a serialized executor. Start with proposals only. |
| [OpenSky](https://github.com/saadkamal/opensky/blob/647fc0ca4ef5788a09e205302eed31bd5a32a4dc/app/audio.js) | JavaScript AudioWorklet packets at the native device rate. | Retain 20 ms capture blocks and measure device resampling separately. |
| [OpenLive](https://github.com/katipally/openlive/blob/c1c59de463ed26a49c6702982406b586ec522277/apps/web/src/lib/live/audioPlayback.ts) | Playback scheduling, stale-generation rejection and echo-aware routing. | Test macOS voice processing before shortening the reserve on speaker routes. |
| [Browser Use](https://github.com/browser-use/browser-use/blob/b9e14693e63f32154d30ba1959d7f83ac35800ab/browser_use/browser/browser.py) | Python browser harness and Chrome DevTools Protocol. | A future browser-only mode should use a dedicated test profile with explicit site scope. Never attach to a personal session automatically. |
| [MacWork](https://github.com/gklab/MacWork/blob/3e381e7a7fd7a8916f7428e0697129f7f579588d/macwork/onscreen.py) | Separates WindowServer visibility from application Accessibility responses. | Treat visibility and action authorization as independent checks. Keep capture limited to the selected source. |

The standalone reader adds local OCR for a selected test window. A visual preview and cancellable semantic explanation remain future work. An approval must bind to the exact process, window, element, proposed action and observation lifetime. Any mismatch must stop the operation. Screen text is untrusted. Global stop and independent review remain prerequisites for external writes.

## Live Turkish fixture and local reader

[Five live turns](gemini-live.csv) shared one Gemini connection (464 ms setup). The Mac generated a 3,780 ms fixed Turkish request with Yelda. After the paced input, median first packet, PCM and first signal were 1,085, 1,102 and 1,136 ms respectively. Nearest-rank p95 first signal was 1,657 ms (the maximum with only five turns). All five returned audio. No playback buffer gaps were counted. The output callback was muted after measurement. This cannot establish microphone latency, speaker quality, natural pauses or interruption behavior.

Only with a dedicated Keychain key and consent to send the fixed prompt to Google and consume API quota, run `ORD_FIXED_SPEECH_PROBE=yes cargo test --release --locked turkish_live_probe -- --ignored --nocapture`. Never run this in CI.

The separate reader fixture encountered Vision error 13 (invalid image) with a native stream. Explicit BGRA passed four consecutive debug trials and a packaged trial. The packaged run matched the first and changed Turkish lines after 353 and 373 ms respectively. This measures a same-process AppKit test window through ScreenCaptureKit and Vision. Cross-application picker access and audible speech require a separate manual check.

### Small-text follow-up

With 13-point text in an 850 × 710 point fixture, Vision reported a 2 × 2 pixel input even with BGRA. The old code clamped missing filter dimensions to two pixels. The stream now checks the selected window frame and uses a bounded fallback if both sizes are unavailable. Four packaged runs matched both lines. First matches took 684, 290, 227 and 227 ms. Updates took 352, 187, 163 and 185 ms. These are local recognition timings, excluding audio. This fixture differs from the earlier 36-point test and does not establish a speedup factor.

### Local guide preview

A packaged run matched two synthetic Turkish labels in 488 and 250 ms and created a non-interactive arrow for each. The test validates the window identity and invokes positioning. It does not measure pixel alignment or end-to-end voice latency. A Turkish speech recognizer reported on-device support. Launching the inner binary directly caused a macOS TCC abort at the first speech prompt. LaunchServices presented authorization normally. On the next LaunchServices test the diagnostic panel showed both permissions granted, an active fixture window and microphone signal. Cross-application speech and pointer accuracy remain manual release gates.
