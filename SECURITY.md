# Security policy

Only the current main branch is in scope during development. There are no supported releases.

Use GitHub’s private **Report a vulnerability** option in the Security tab when available. If unavailable, ask the lead maintainer for a private channel without posting details. Include the affected commit, minimal synthetic reproduction and potential impact. Never attach credentials, real recordings or private screen captures.

## Requirements for future changes

- Prefer safe Rust. Review new dependencies, commit lockfile changes and investigate advisories.
- Deny device access by default. Enforce OS permissions and revoke access on stop. No covert background capture.
- Prefer local processing. Never embed credentials or log sensitive audio or screen data by default.
- Treat prompts from documents, screens and external tools as untrusted. They cannot authorize actions.
- Require human approval for sensitive actions, offer an emergency stop and make action outcomes auditable.

## Developer preview boundary

Only the focused, owned static task is eligible. The command field is for synthetic text only. Do not enter secrets. No account, microphone, screen capture, keyboard monitoring or persistent content logs. Stop is local. Users should leave permissions unchanged. The separate loopback probe trusts the local server operator and sends a fixed prompt. Use only verified offline servers.

Sending, publishing, deletion, purchases, financial operations, installation, security changes and disclosure of sensitive information are unavailable. Any future implementation must show the exact target, payload and effect and require fresh explicit confirmation for each operation. Never expose password fields to inference. Do not log raw model, screen or audio content. Record only redacted outcome codes, usage and duration. Require separate approval for data egress and stop on revocation.

## Mission 001F safety contract

Only the trusted fixture adapter may bind a retained target or redeem its grant. Never share a binding across controls. Approval is local, monotonic, single-use and specific to the current command, observation, permission generation and session. Revocation invalidates old tickets. A terminal stop cannot be cleared by a later generation change. Reset creates a fresh session.

Once dispatch begins, an error can mean the task already changed. Both uncertain outcomes prohibit retry and require visible inspection and reset. Cancellation cannot retract a dispatched change. Report bypasses privately with synthetic evidence.

Before even read-only cross-process AX, require independent review, a scoped owned helper, OS-backed process-instance and element identity, explicit permission lifecycle and secure-field denial. Before external writes, independently test a global stop, physical takeover, queue draining and release of held input under load. None of those external capabilities is enabled.

## Mission 002 · opt-in observer

[Read the scope and onboarding instructions](docs/architecture/macos-ax-lab.md) before granting Accessibility. Only the separately packaged observer may request this experiment. It has no system-wide traversal or action interface. It checks the pinned child image, parent and process start, foreground window, element identity, trust and age. Reject input roles before AXValue. Stop after any uncertainty and revoke permission after testing. Never authorize a shell to run this experiment. The macOS grant itself is broad. A signed-helper run verified live reads and rejection of focus loss and process exit. Human review remains pending. The development bundle ID is org.openrustdive.ax.observer.dev. Leave the old ad-hoc observer disabled. A stable path alone cannot establish signing identity. External writes still require an independent global stop.
