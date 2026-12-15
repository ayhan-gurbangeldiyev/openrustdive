# From voice to supervised computer use

## Evidence and limits

The [Skydive product description](https://openai.com/index/meet-skydive/) describes a GPT-6 family model, continuous screen video, streaming audio tokens, concurrent observation and action, interruption, annotations and user takeover. Its reported reaction benchmark compares a visual stimulus to a click against a particular ChatGPT configuration. OSWorld 2.1 measures longer task completion. Neither measures first audible response. The [system card appendix](https://deploymentsafety.openai.com/gpt-6-1-terra/skydive) describes real-time checks before actions. These references do not establish the implementation language, private inference configuration or an equivalent public API.

OpenRustDive can reproduce interaction patterns independently. Performance parity, model internals and equivalent safety coverage are unproven. A native Rust client can reduce local work but cannot remove network delay, provider turn detection, model inference or application rendering time.

## Staged implementation

| Stage | Boundary and evidence required |
| --- | --- |
| 1. Voice lab, current draft | AppKit owns consent and stop. The audio callbacks exchange bounded chunks with the Rust session worker. Google supplies conversational audio. A separate opt-in transcription path accepts three local game commands. No external actions. |
| 2. Observe, standalone reader preview | The [ScreenCaptureKit picker](https://developer.apple.com/documentation/screencapturekit) selects a single window. Local Vision reads BGRA frames at up to five per second. Turkish speech announces up to three new lines. Further release gates follow. Drop obsolete frames instead of replaying a backlog. Stop on window replacement, lock, permission loss or uncertain identity. No image upload by default. |
| 3. Explain, planned | For an opted-in fixture, fuse timestamped read-only Accessibility observations with a local frame. Treat visible text as untrusted data. Mark a suggested target in an overlay that accepts no input. Never infer permission from the screen. Review data exposure and provider capabilities before considering a separate cloud visual mode. |
| 4. Act, blocked | Require independent review of the core and observation engine. Add a global emergency stop independent of model and networking, manual takeover, expiry, target revalidation and per-action authorization. Reject ambiguous or secure fields. Begin with a reversible action in a project-owned fixture. No general desktop execution in this lab. |

## Measurement protocol for contributors

Measure response and reliability together. Use controlled prompts, the same audio route and multiple cold and warm batches. Report sample count, failures, p50 and p95. Never include raw audio, full screen content or keys in reports.

- Transport setup runs from DNS/TCP start through server setup acknowledgement. It excludes microphone and Keychain prompts.
- Measure end of user speech to first audible sample separately, using a synthetic reference and a controlled loopback rig. Server turn detection and queue prefill both contribute. Current UI counters only cover local prefill and queue depletion.
- For interruptions, measure input onset to last old playback sample. Test headphone and speaker routes separately. No echo canceller has been validated.
- For vision, measure fixture stimulus to first correct overlay, maximum observation age and wrong-target rate. An overlay is not a click benchmark.
- Safety regressions block promotion regardless of latency. Test cancellation, focus changes, stale identity, lost permissions and denial. A stop cannot undo already transmitted data.

## Open-source release review

Following [OpenSSF Scorecard guidance](https://github.com/ossf/scorecard/blob/main/docs/checks.md), maintain a read-only CI token, pinned automation, locked dependencies, private security reporting and independent code review. The repository already has contribution guidelines, issue templates and CODEOWNERS. The lab is independently locked. Its CI path must never depend on a maintainer key.

Before a downloadable build, reconcile the repository security and privacy statements with optional cloud audio, confirm current provider terms and trademark use, verify dependency notices for the distributed binary, and test a signed, notarized package on a clean Apple Silicon Mac. Publish checksums and a changelog with the exact reviewed commit. Do not ship the local ad-hoc build. Separate source availability from binary distribution.
