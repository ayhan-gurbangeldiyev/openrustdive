# Ayhan Gurbangeldiyev · launch drafts

Internal planning copy for review. No announcements or program applications submitted. OpenRustDive is independent of Apple, OpenAI and all other vendors. No affiliation or endorsement. Include this disclosure in published descriptions and link to the tested revision. Wait for a reviewed build before inviting broad testing.

**AI Engineer | Founder & Maintainer of OpenRustDive | Rust · AI Agents · Computer Use · Open Source**

## Profile README draft

I'm Ayhan Gurbangeldiyev. I build OpenRustDive, an open-source computer-use agent project for macOS Apple Silicon. My first question is how to make a proposed action easy to inspect and cancel. The Rust prototype changes one sample task. A model-agnostic desktop assistant with voice interaction is the longer-term goal. [Read the design and contribute](https://github.com/ayhan-gurbangeldiyev/openrustdive).

**Repository description** · A Rust AI agent project for macOS Apple Silicon. Try a local approval loop on a sample task. Voice and cross-app control are planned.

**Topics** · rust, macos, apple-silicon, accessibility, appkit, computer-use, local-first, ai-agents

**README introduction** · OpenRustDive explores what a computer-use agent should be allowed to do. Run two commands offline, inspect a change and withdraw permission before it happens.

**Portfolio** · As founder and maintainer, I’m developing a Rust desktop assistant with a portable policy engine and native AppKit interface. The first developer build tests a reversible task in its own window. A separate test measures local model responses.

## Announcement drafts

**LinkedIn** · What happens if you change your mind between asking an assistant and letting it act? In OpenRustDive I started with a task that can be completed or reopened. Switch windows and its pending approval expires. I’m looking for feedback on how to test cancellation under load before exploring other apps. The design and benchmark method are open for review.

**X** · OpenRustDive is my Rust experiment in user-approved computer use. Preview a change, switch focus and try to apply it. The request should be gone. Apple Silicon developer fixture only. Feedback welcome on the stop tests.

**Show HN** · Show HN: OpenRustDive, a Rust/AppKit sandbox for revocable desktop actions

I built a small offline Mac window to test what can go wrong between observation and execution. You can build from source, try the two commands and inspect the policy tests. The benchmark times an in-process change with synthetic approval. How would you measure cancellation independently of the main event loop?

**r/rust** · I maintain OpenRustDive. I’m using a non-cloneable grant between a safe Rust session and a small AppKit boundary. I’d appreciate feedback on binding a future grant to a specific process and UI generation. The current fixture has one immutable target.

**r/LocalLLaMA** · I'm testing a local text route separately from desktop actions. A repeated READY prompt exposed how much warm-cache timing can differ from the first request. Which synthetic structured-output corpus would you use before trying tool proposals?

**Contributor invitation** · Help reproduce a [benchmark](../BENCHMARKS.md), review stale approvals or test keyboard navigation. Choose one [small task](../issues.md). No AI subscription needed.

## Technical article and 45-second demo

Article outline for “Designing stop before desktop automation” — show the stale preview problem, diagram the single-use grant, reproduce a denied action, distinguish event latency from synchronous timing, then specify a global stop experiment for a future voice AI agent.

| Time | Screen and narration |
|---|---|
| 0–8 s | Show the app alone. “This is OpenRustDive on Apple Silicon. Only this sample task can change.” |
| 8–18 s | Preview complete task. “It still says Open. I can inspect the proposal.” |
| 18–27 s | Press Stop. “My pending approval is gone.” |
| 27–38 s | Reset, preview, apply. “The app reads back Complete. I can reopen it.” |
| 38–45 s | Show tests. “Voice and external control are planned. Help test the boundaries.” |

Publish one reproducible demo and article after review. Link the exact commit, machine, limitations and issue list. Respect community rules and respond to technical questions. Track reproducible reports and merged fixes. No mass posting, manufactured engagement or invented adoption.

## Maintainer support · checked 2026-12-15

| Program | Requirements and readiness |
|---|---|
| [OpenAI Codex for Open Source](https://openai.com/form/codex-for-oss/) | Primary or core maintainers of active public projects, reviewed on maintenance, adoption and ecosystem value. Selected applicants can receive six months of Pro. Document triage, usage and release history first. |
| [Claude for Open Source](https://claude.com/contact-sales/claude-for-oss) | Six months of Ultra for selected contributors. Routes include 500 dependent repos, 100 dependent packages or 200,000 monthly downloads, recognized core roles, 100 external merged PRs or 20 unique external merged contributors in a year. No qualifying evidence established here. |
| [GitHub Sponsors](https://docs.github.com/en/sponsors/receiving-sponsorships-through-github-sponsors/about-github-sponsors-for-open-source-contributors) | Eligible contributors in supported regions can complete profile, payout and tax onboarding. Check personal eligibility privately. No onboarding or funding assumed. |
