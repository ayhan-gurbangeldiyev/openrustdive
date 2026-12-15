# How a command becomes a change

**Your computer. Your models. Your control.** The first test is deliberately small. A user can ask to change a sample task, see the effect in advance and revoke approval without giving access to other applications.

## Implemented on Apple Silicon

```text
Command → Session.preview → AppKit fixture observation → Offline planner
        → policy and exact intent check → visible proposal (one slot, 15 s)
Apply once → fresh observation and intent check → consume grant → set label
           → read state and revision again → verified result or stopped recovery
Stop → discard pending proposal and latch until reset
```

The desktop retains one window and one immutable control reference. Read only a noneditable AXStaticText cell with the expected identifier in the key window. Accept two values and pass an enum to core. Never parse on-screen text as an instruction. Changing text or losing focus invalidates the proposal. Recheck expiry, state and revision at confirmation. Every approval captures a typed revision, session ID, cancellation generation, intended action, monotonic 15-second deadline and opaque binding. The binding uses a process-local instance token plus unique target, window, element and permission-generation tokens. A trusted adapter retains one immutable window and element pair per binding. Replacement requires a new binding and permission changes must invalidate its generation. These serials have no OS or cross-process authority.

The panel moves the ticket out of its slot before dispatch. The core rechecks identity, state, revision, command and expiry against a fresh read. The adapter redeems a borrowed single-use grant at the setter boundary. A successful atomic generation change consumes the authorization. A cancellation handle can revoke stale work or latch zero from another thread. A stop after that boundary cannot undo a write already started. There is no external event queue or independent global shortcut.

| Outcome | User-visible behavior |
|---|---|
| RejectedBeforeDispatch | No grant redeemed. Refuse the request. |
| AppliedAndVerified | Setter returned success and identity, next revision, generation and value match. |
| AppliedButUnverified | Setter returned success but read-back failed or changed. The effect may already be present. |
| OutcomeUnknown | Dispatch started and the adapter reported an error. The effect may already be present. |

Both uncertain outcomes stop the session. Clear pending work, disable commands, require **Inspect task** to read current state, then **Reset session** to acknowledge it. Failed inspection stays stopped. No automatic retries.

The previous mutable RefCell guards spanned native methods that may synchronously invoke delegates. The panel now clones an Rc in a short borrow and stores the fixture revision and pending ticket in cells. Nested preview, confirmation and reset are rejected while invalidation and Stop remain available. Native smoke exercises a synthetic nested callback and recovery presentation. This cannot rule out every AppKit callback ordering.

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

## Current release boundary

Only Apple Silicon macOS is active. Keep the existing Rust core. Prioritize native AppKit and objc2 behavior, Accessibility, ScreenCaptureKit, Core Audio and measured Metal acceleration where appropriate. Frame processing and voice remain gated. See [ADR 2](decisions/0002-fixture.md).

## Mission 002 · isolated read-only experiment

The [macOS AX lab](architecture/macos-ax-lab.md) builds two separate Rust executables. The AppKit helper owns all UI. The observer owns signature and process checks, bounded AX reads and timing. It has no action adapter or connection to the desktop planner. The desktop fixture described above remains unchanged. Mission 002F verified live, read-only AX on the signed helper. Anonymous siblings cannot supply values. A unique per-launch identifier is mandatory. In lifecycle mode a second owned helper takes focus. Loss of foreground, target replacement or termination invalidates the observation session.
