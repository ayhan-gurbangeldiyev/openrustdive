# Preliminary architecture

Only `crates/core` exists. It exposes the package version and forbids unsafe code. The boundaries below are proposals for review.

1. A platform adapter requests a narrow, revocable capture permission and returns only the user-selected context.
2. A local or explicitly authorized remote model proposes a typed action. Text on screen and tool output remain untrusted data.
3. A policy layer checks scope, target and current permissions. Sensitive changes require a preview and a fresh user decision. A changed target invalidates approval.
4. An executor rechecks platform permissions before acting. An independent stop control must cancel pending work and prevent new actions.
5. An audit view explains what was requested, allowed and executed without storing raw screen or audio content by default.

Keep model providers replaceable. Require a separate decision before adding an MCP bridge, device pairing, persistent learning or privileged platform bindings.
