# Contributor automation

Read CONTRIBUTING.md, SECURITY.md and docs/ARCHITECTURE.md before changes. Stay on a focused branch. Preserve unrelated changes. Use Rust 2024 for application code. Keep unsafe bindings isolated and document their invariants.

Use owned synthetic fixtures only. Never inspect other applications, credentials or real screen and audio input in tests. No external model calls without explicit permission. Never bypass a review or publish artifacts automatically.

Run the README checks. Report untested platforms, security limitations and exact evidence. A human contributor must review and take responsibility for generated changes.
