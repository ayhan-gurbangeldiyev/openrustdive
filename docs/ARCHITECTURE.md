# How a command becomes a change

**Your computer. Your models. Your control.** The first test is deliberately small. A user can ask to change a sample task, see the effect in advance and revoke approval without giving access to other applications.

## Implemented on Apple Silicon

```text
Command → Session.preview → AppKit fixture observation → Offline planner
        → policy and exact intent check → visible proposal (one slot, 15 s)
Apply once → fresh observation and intent check → consume grant → set label
           → read state and revision again → verified result or error
Stop → discard pending proposal and latch until reset
```

The desktop retains one window and one immutable control reference. Read only a noneditable AXStaticText cell with the expected identifier in the key window. Accept two values and pass an enum to core. Never parse on-screen text as an instruction. Changing text or losing focus invalidates the proposal. Recheck expiry, state and revision at confirmation. Verification failure can mean the change occurred. Stop and inspect before retrying. No automatic retries.

The portable [core](../crates/core/src/lib.rs) forbids unsafe Rust. Its [ports](../crates/core/src/ports.rs) separate observation, input, credentials, speech and model I/O. [AppKit](../apps/desktop/src/mac.rs) owns UI lifetimes, FFI, permission preflight and dispatch on the main thread. Its NSAccessibility read is in-process. No AXUIElement traversal, microphone, screen frames, global events, external actions or credential storage. Stop and ⌘. operate inside the app. One pending item, no held keys.

The [registry](../crates/core/src/registry.rs) routes by explicit provider, capability and consent. The only desktop planner is deterministic. The [separate probe](../crates/providers/src/lib.rs) cannot issue grants. See [compatibility and billing](provider-compatibility.md).

## Planned boundaries and decision gates

1. **Ask** extends today's two text commands. Add scoped Observe, Inspect, Find and WaitForState on an owned helper. Bind every snapshot to process, window, element, focus, revision, time and permission generation. Exclude secure subroles before value reads. Add Click, TypeText, PressKey, Scroll and LaunchApprovedApp one at a time with typed bounds. Verify a declared postcondition or stop. Prefer AX actions. If semantics fail, ask for a selected region, convert points using display scale and require fresh visual confirmation. Uncertain targets fail closed.
2. **Dictation** begins with a prerecorded synthetic clip, then opt-in push-to-talk. Show the microphone state throughout. Use separate capture → bounded PCM frames → local STT → editable draft. Recheck the approved active field at insertion. Never auto-send. Stop and device loss purge buffers.
3. **Live** runs audio input and playback independently of visual sampling. Compare local STT → text reasoning → TTS against one persistent duplex session. VAD detects takeover, interrupts playback and cancels generation. Drop stale chunks by generation. Tool deltas accumulate until complete and schema-checked. Only the policy can grant execution. Share redacted observations under separate consent.

Before external input, add an independent global stop, a cancellation token per session, bounded queues, a held-input ledger and a single release path on stop, loss of focus, revocation or disconnect. Validate again immediately before dispatch. Untrusted providers can propose, never approve. Shell execution is outside scope. See [security](../SECURITY.md).

### Proposed latency profiles

| Profile | Observation and reasoning | Resource bound |
|---|---|---|
| Fast | Local exact intent and cached AX, fresh checks on commit | No vision |
| Balanced | AX changes first, deduplicate and crop selected regions on demand | Latest frame only, adaptive 1–3 fps |
| Quality | Higher resolution crop for ambiguous targets, explicit second look | Two samples per decision, ask when uncertain |

Reuse authorized connections. Parallelize audio and selected-window preprocessing off the UI thread. Invalidate caches on focus or permission changes. Drop obsolete observations, prioritize stop over data and never dispatch a speculative partial action. [Benchmarks](BENCHMARKS.md) define measurement boundaries.

## Code growth

Keep planning, policy and timing together while there is one fixture. Extract platform crates at the second adapter, audio at the first stream, storage at first secret and a benchmark crate at the second harness. Keep the probe CLI in providers. Existing branding and docs/decisions stay canonical. Pairing, persistent learning, MCP and privileged actions each require a separate decision. See [ADR 2](decisions/0002-fixture.md) and [Windows research](architecture/windows-port.md).
