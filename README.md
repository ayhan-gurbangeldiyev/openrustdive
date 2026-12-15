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

**Speak. See. Act. At Rust speed.**

<details><summary>Watch the 20-second concept preview · simulated interactions</summary>

![OpenRustDive voice and workspace concept](branding/teaser.webp)

</details>

**OpenRustDive** is an early-stage open-source project exploring voice, screen understanding and user-approved computer control in Rust.


**Founder, Creator, and Lead Maintainer** · [Ayhan Gurbangeldiyev](https://github.com/ayhan-gurbangeldiyev)

Today the workspace contains a metadata-only Rust library and a smoke test. There is no runnable agent, device access, model integration or stable release.

## Why build it?

A task as simple as moving a date from a message into a calendar can span several apps. A voice assistant may understand the request yet lack the screen context to carry it out. We want people to choose what an agent can see, inspect its proposed changes and decide when it may act.

## Planned experience

- **Speak** — Give instructions by text or real-time voice.
- **See** — Share a chosen screen region for visual understanding.
- **Act** — Review a proposed action before permitted mouse, keyboard or application automation.
- Explore reusable workflows learned with consent, local and cloud models, MCP tools and cross-device tasks.

The current development cycle targets Apple Silicon macOS only. Other platforms are deferred. The [read-only AX lab](https://github.com/ayhan-gurbangeldiyev/openrustdive/pull/6) is under review. The [film and rendering instructions](motion/README.md) illustrate planned interactions.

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
