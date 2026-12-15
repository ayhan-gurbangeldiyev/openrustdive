<p align="center"><img src="site/android-chrome-512x512.png" alt="OpenRustDive amber gear and pointer in a frosted glass frame" width="132"></p>

# OpenRustDive

**Speak. See. Act.**

[Project website](https://ayhan-gurbangeldiyev.github.io/openrustdive/) · [Privacy policy](https://ayhan-gurbangeldiyev.github.io/openrustdive/privacy.html) · [Roadmap](docs/ROADMAP.md) · [Brand assets](docs/BRANDING.md)

An open-source, Rust-powered, cross-platform computer use agent in early development.

**Founder, Creator, and Lead Maintainer** · [Ayhan Gurbangeldiyev](https://github.com/ayhan-gurbangeldiyev)

Today the workspace contains a metadata-only Rust library and a smoke test. There is no runnable agent, device access, model integration or stable release.

## Why build it?

A task as simple as moving a date from a message into a calendar can span several apps. A voice assistant may understand the request yet lack the screen context to carry it out. We want people to choose what an agent can see, inspect its proposed changes and decide when it may act.

## Planned experience

- **Speak** — Give instructions by text or real-time voice.
- **See** — Share a chosen screen region for visual understanding.
- **Act** — Review a proposed action before permitted mouse, keyboard or application automation.
- Explore reusable workflows learned with consent, local and cloud models, MCP tools and cross-device tasks.

No platform currently supports agent automation. We plan to explore Windows, Linux and macOS first, then Android, iOS and iPadOS within each platform’s permission limits. CI targets desktop Rust builds only.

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

The [preliminary architecture](docs/ARCHITECTURE.md) separates observation, model proposals, authorization and execution. We plan to process data locally where practical, keep model choice open and require consent before sharing data with a cloud provider. Screen content is untrusted. Sensitive actions need human approval and users must be able to stop automation.

## Participate

Read the [roadmap](docs/ROADMAP.md), [contribution guide](CONTRIBUTING.md), [conduct rules](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md). [Maintainers](MAINTAINERS.md) review changes to the project scope and permission model.

## License and independence

Choose either the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE) for original project code.

OpenRustDive is independent of MyPrim, OpenAI, the Rust Project and the Rust Foundation. Rust identifies the programming language used here.
