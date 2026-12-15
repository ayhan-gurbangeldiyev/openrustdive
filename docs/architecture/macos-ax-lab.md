# Mission 002 · read-only Accessibility lab

Depends on draft PR #5 at b8ea8f7bf356569faa775b03d2dc0c252c305710. Apple Silicon macOS only. Separate from the desktop and Native UI work. No release approval. No network, speech, capture, input injection or external writes.

## Build and run

Use Xcode Command Line Tools, exactly one valid Apple Development signing identity with access to its private key, and rustup on a logged-in Mac. In the Mission 002 checkout run these commands in the same shell.

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
rustup target add aarch64-apple-darwin --toolchain 1.100.1
APP="$(./scripts/package-ax-lab.sh)"
printf '%s\n' "$APP"
./scripts/run-ax-lab.sh "$APP" --identity
./scripts/run-ax-lab.sh "$APP" --check
```

The identity preview briefly opens a native sample window showing Ready and measures process, signature and trust preflights only. The observer owns the helper's lifetime. Launch via the script to see the result. Double-clicking the observer runs only a trust check and exits. A plain Cargo build has no helper pin and cannot observe. Keep the locally built bundle together. Never disable Gatekeeper.

The check exits nonzero without authorization. To opt in, verify the build, open System Settings → Privacy & Security → Accessibility, select + and press Command-Shift-G. Paste the absolute path printed above and enable only **OpenRustDive AX Observer**. macOS grants broad system access. The program restricts itself to its own helper. Do not authorize a terminal, IDE, helper or unrelated application. Use the installed copy under ~/Applications/OpenRustDive. A change in signing requirements may require fresh authorization. Remove stale entries.

```sh
./scripts/run-ax-lab.sh "$APP" --check
./scripts/run-ax-lab.sh "$APP" --once
./scripts/run-ax-lab.sh "$APP" --lifecycle
./scripts/run-ax-lab.sh "$APP" --bench
```

Keep the sample window frontmost. Exit on any error. After testing disable the observer in Accessibility. Repeat --check and expect STOP Permission. Do not retry automatically. If the launcher reports no completion marker, record a failed launch separately.

## Security boundary

- The helper contains a titled AppKit window and one static text field. The packaged observer has no PID, content, bundle or path selection arguments. Its only candidate is its nested helper executable. It checks the static signature against the expected identifier and a CDHash compiled into the observer after signing the helper. Before reading it verifies the live guest via Security.framework. The script signs nested code first with Apple Development and the hardened runtime, then pins the signed helper hash in the observer. Trust the local source, build and directory. A compromised build or host is outside this experiment.
- A startup pipe and randomly generated per-launch window and label identifiers bind the references to this instance. Validate parent PID, PID, canonical executable path, process start timestamp and liveness from Darwin process metadata. Keep the child unreaped until all observations stop. Closing the observer's pipe ends the sample. Process validation never searches the list of running applications.
- Only AXUIElementCreateApplication for that child is used. Require AXFrontmost, its focused window, role and matching window identifier. Read at most eight direct children and fail when the cap is reached. No recursive search or global focused-element lookup. Accept one exact static label. Reject input roles, secure or unknown subroles, wrong identity and unrecognized values. Only the expected absence of an AX subrole on a static label is accepted. No value read on a denied gate. Compare in memory to Ready. Never log the value.
- Use CFEqual to compare retained window and element references across warm samples and again after each read. Revalidate trust, identity, role and focus around the value access. Discard uncertain results and invalidate the session on error. This is a point-in-time check. A focus or trust change between checks cannot be ruled out. No grant or action can be derived from an observation.
- Each AX reference has a 150 ms messaging timeout. A 750 ms monotonic acceptance deadline rejects stale work. This is not a hard interrupt for a hung OS call. The startup handshake uses a five-second timeout. No background polling. Only explicit single observations or finite benchmark batches are supported.

## Measurement protocol

Report nearest-rank p50/p95 in microseconds. Cold means 40 fresh AX application references in one helper lifetime. Warm means 200 observations after one priming read with a retained application reference. Both rediscover and recheck the elements and perform the same trust and signature checks. The AX connection column includes handle creation or retrieval. The first IPC can occur during discovery. Value measures the allowlisted AXValue comparison. Validation includes live code checks, subsequent trust checks and repeated discovery. Permission is the first trust check per observation. Complete includes all observation stages. No launch, setup delay or logging in per-sample timings.

Resource counters use Darwin getrusage for the observer and its exited child. CPU percentage uses process CPU time divided by elapsed time inside the command. Startup before the timer, helper initialization, the deliberate 1.8 s identity preview or 600 ms AX settling delay and teardown affect interpretation. Peak RSS is bytes. These figures do not isolate steady-state AX costs.

## Historical Mission 002 preflight evidence · Apple M2 Pro, macOS 27.2.1, Rust 1.100.1

41/41 Rust tests passed. The existing 30 tests are unchanged. Eleven new tests cover a mismatched executable via Security.framework, malformed pin, process restart, PID reuse, termination, permission loss, focus, replacement window, stale element, field-type denial and deadline. Except for static identity validation, adverse conditions use deterministic gate inputs. They do not establish live system revocation coverage. Formatting, locked Clippy with warnings denied, locked ARM64 workspace release, cargo audit, cargo deny check, bundle verification and the native helper launch passed.

| Preflight only | n | p50 µs | p95 µs |
|---|---:|---:|---:|
| Fresh observer trust call |39|12894.250|15731.000|
| Warm child process lookup |200|2.917|8.167|
| Warm live code check |200|357.375|760.458|
| Warm observer trust call |200|1.291|4.458|

The final fresh-process batch yielded 39 explicit denials in 40 launches. One launch had no timing record. Warm identity checks completed 200/200 with no failures. Permission remained denied. One identity preview reached the startup handshake and verification in 189.462 ms. Over 2.170444 s the observer consumed 0.116027 CPU seconds (5.35%, peak RSS 9,469,952 bytes) and its helper 0.247338 CPU seconds (11.40%, peak RSS 86,523,904 bytes).

## Mission 002F · diagnosis and upgrade

With trust confirmed, the original --once and --bench stopped at Absent. Scoped diagnostics isolated child AXIdentifier error -25212 (no value). Setting the identifier on both the field and cell alone still failed. Another static text child has no identifier. Discovery now skips only nonmatching or absent candidate IDs. No fallback by position, text or title. The selected label must have one exact match. Missing window or selected label identity fails. Permission and transport failures still abort. Diagnostic messages use fixed scope and attribute names and numeric codes, never content.

--lifecycle launches two separately validated helpers, reads each and confirms that losing focus invalidates the first session. Closing the second helper's lifetime pipe must cause Terminated, then Stale. No global focus lookup or event injection.

The new development observer uses org.openrustdive.ax.observer.dev at ~/Applications/OpenRustDive/OpenRustDive AX Observer.app to separate it from the previous ad-hoc test copies. Each update verifies both signatures and checks old and new designated requirements against one another before moving the existing copy to an ignored build folder. Three in-place upgrades retained Accessibility trust on the test machine despite different code hashes. No general guarantee across certificate, team, OS or distribution changes. See [Apple TN3127](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements/) and [Apple code signing](https://developer.apple.com/documentation/xcode/creating-distribution-signed-code-for-the-mac/). No automatic TCC reset or ad-hoc fallback. Development builds are for local testing only.

[Live results and caveats](../BENCHMARKS.md#mission-002f) supersede the original preflight-only status.
