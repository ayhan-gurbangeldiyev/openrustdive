# Governance

[Ayhan Gurbangeldiyev](MAINTAINERS.md) is founder and initial maintainer. The maintainer triages reports, records design decisions, reviews releases and controls access. No contributor receives a role automatically.

Discuss changes in a focused issue. For new privileges, providers, dependencies or persistence, propose a short ADR under docs/decisions with alternatives, data flow, rollback and tests. Record dissent and the maintainer decision in the PR. Require green CI, resolved conversations and independent code-owner review. If the sole owner authored the change, it stays blocked until an eligible reviewer is available. Never bypass protection.

Keep MIT OR Apache-2.0 for existing code. Prefer permissive dependencies with clear grants, review transitive features, native code, model weights and redistributable notices. Update Cargo.lock, run cargo deny check licenses bans sources and cargo audit. Report issues under [SECURITY.md](SECURITY.md). Follow [conduct rules](CODE_OF_CONDUCT.md).

Current CI builds, tests, formats and lints the workspace across three hosts. Keep read-only checkout and no PR secrets. Proposed follow-up CI pins the toolchain from rust-toolchain.toml, adds a macOS aarch64 release build and separate core tests, and schedules RustSec and license checks using reviewed pinned tools. Retain repository secret scanning and push protection. GUI tests require an isolated logged-in machine.

Release only reviewed commits. Require changelog, security and privacy review, tested packages, dependency notices, signing, notarization, checksums and explicit founder authorization. No automatic publication from pull requests.
