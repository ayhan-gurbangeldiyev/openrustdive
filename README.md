<p align="center">
  <a href="https://ayhan-gurbangeldiyev.github.io/openrustdive/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="branding/readme-dark.png">
      <img src="branding/readme-light.png" width="100%" alt="Meet OpenRustDive — Speak. See. Act.">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://ayhan-gurbangeldiyev.github.io/openrustdive/"><strong>Project website</strong></a> ·
  <a href="docs/ROADMAP.md">Roadmap</a> ·
  <a href="https://ayhan-gurbangeldiyev.github.io/openrustdive/privacy.html">Privacy policy</a> ·
  <a href="docs/BRANDING.md">Brand assets</a> ·
  <a href="https://github.com/ayhan-gurbangeldiyev/openrustdive/discussions">Discussions</a>
</p>

<p align="center">
  <a href="https://github.com/ayhan-gurbangeldiyev/openrustdive/actions/workflows/ci.yml"><img src="https://github.com/ayhan-gurbangeldiyev/openrustdive/actions/workflows/ci.yml/badge.svg?branch=main" alt="Rust CI on main"></a>
  <a href="https://github.com/ayhan-gurbangeldiyev/openrustdive/actions/workflows/pages.yml"><img src="https://github.com/ayhan-gurbangeldiyev/openrustdive/actions/workflows/pages.yml/badge.svg?branch=main" alt="Website workflow on main"></a>
</p>

**OpenRustDive** is an open-source Rust project for Apple Silicon macOS. Our goal is a native AI assistant for voice, screen understanding and user-approved actions.


**Founder, Creator, and Lead Maintainer** · [Ayhan Gurbangeldiyev](https://github.com/ayhan-gurbangeldiyev)

**Your computer. Your models. Your control.**

The Apple Silicon developer preview lets you inspect and approve a change to one sample task. Run `cargo run --locked -p openrustdive` on a Mac with rustup and Xcode Command Line Tools. Preview **complete task**, then choose **Apply once** or **Stop**. No account or system access grants required.

[Local package and test guide](docs/release-preview.md) · [Measurements](docs/BENCHMARKS.md) · [Provider status](docs/provider-compatibility.md) · [Governance](GOVERNANCE.md)

The desktop is offline. An optional command tests a local model with synthetic text only. Voice, screen capture and external actions are planned. No public binary release.

## Why build it?

A task as simple as moving a date from a message into a calendar can span several apps. A voice assistant may understand the request yet lack the screen context to carry it out. We want people to choose what an agent can see, inspect its proposed changes and decide when it may act.

## Planned experience

- **Speak** — Give instructions by text or real-time voice.
- **See** — Share a chosen screen region for visual understanding.
- **Act** — Review a proposed action before permitted mouse, keyboard or application automation.
- Explore reusable workflows learned with consent, local and cloud models, MCP tools and cross-device tasks.

This development and release cycle targets Apple Silicon macOS only. Other CI hosts run inexpensive Rust portability checks. They have no application release targets. Website files in site/ and website checks are separate from the Rust app.

Mission 001F binds a single-use approval to one fixture, session and action. If the result is uncertain, inspect the task and reset explicitly. The stop button is in-app only. [Verification](docs/BENCHMARKS.md) records 15/15 Rust tests in Mission 001 and 30/30 after hardening.

## Build from source

Install stable Rust and Cargo with [rustup](https://rustup.rs/). From the repository root, run the following checks.

```sh
rustup component add rustfmt clippy
cargo fmt --all -- --check
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

## Design and privacy

The [architecture](docs/ARCHITECTURE.md) separates observation, model proposals, authorization and execution. We plan to process data locally where practical, keep model choice open and require consent before sharing data with a cloud provider. Screen content is untrusted. Sensitive actions need human approval and users must be able to stop automation.

## Participate

Read the [roadmap](docs/ROADMAP.md), [contribution guide](CONTRIBUTING.md), [conduct rules](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md). [Maintainers](MAINTAINERS.md) review changes to the project scope and permission model.

## License and independence

Choose either the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE) for original project code.

OpenRustDive is independent of Apple, MyPrim, OpenAI, the Rust Project and the Rust Foundation. Rust identifies the programming language used here.
