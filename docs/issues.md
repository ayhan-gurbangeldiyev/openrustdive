# Contributor issue drafts

These are independent proposals. Use synthetic fixtures and mock credentials. The first five form the recommended engineering queue.

| Problem | Scope and location | Expected behavior | Acceptance criteria | Tests required |
|---|---|---|---|---|
| 1 · In-process AX misses permission failures | Read-only owned helper, apps/desktop/src/mac.rs | Inspect a named element only | Verify PID, role and identifier, stop on revoked access | Wrong PID, password, stale revision and focus loss |
| 2 · Stop depends on the UI thread | Cancellation worker, crates/core/src/lib.rs and desktop | Stop invalidates all generations | Block external actions until separate shortcut and release path exist | Queue saturation, blocked worker, held-key fake and repeated stop |
| 3 · Timing excludes event delivery | Expand desktop bench and BENCHMARKS.md | Measure stop through last release | Separate physical and synthetic samples, publish counts and p95 | Known quantiles, timeouts and foreground loss |
| 4 · Model has no structured proposal path | Local schema adapter, crates/providers | Return a dry-run proposal only | No grant access or fallback. Reject unknown fields and intents | Injection, malformed JSON, timeout, unexpected tool |
| 5 · No local speech baseline | Offline synthetic clip, core/src/ports.rs under crates | Editable transcript only | Report model terms, word error, memory and timing | Silence, interruption, mismatched rates |
| Gemini Live lifecycle unknown | Mock adapter, crates/providers | Normalize duplex and tool events | Expiry interrupts stream and invalidates pending proposals | Lost frame, reconnect, partial tool |
| OpenAI Realtime interruption | Mock event reducer, crates/providers | Cancel playback on takeover | Late audio and duplicate tools ignored | Reordered packets, cancel twice, revoked session |
| Windows portability unverified | docs/architecture/windows-port.md | Map supported UIA patterns to observations | Document secure fields and privilege limits | Synthetic UIA fixture matrix, no elevation |
| First build friction | docs/release-preview.md | New contributor can reproduce smoke test | Record minimum tested OS and toolchain | Fresh Mac build and focus failure |
| English labels embedded | apps/desktop/src/mac.rs | Extract UI strings for localization | Keep command grammar stable and accessibility labels explicit | Turkish expansion, keyboard navigation and clipping |

Suggested labels include good first issue, help wanted, platform:macos, platform:windows, area:rust, area:voice, area:providers, area:security, area:performance, documentation, bug and RFC.
