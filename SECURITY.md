# Security policy

Only the current main branch is in scope during development. There are no supported releases.

Use GitHub’s private **Report a vulnerability** option in the Security tab when available. If unavailable, ask the lead maintainer for a private channel without posting details. Include the affected commit, minimal synthetic reproduction and potential impact. Never attach credentials, real recordings or private screen captures.

## Requirements for future changes

- Prefer safe Rust. Review new dependencies, commit lockfile changes and investigate advisories.
- Deny device access by default. Enforce OS permissions and revoke access on stop. No covert background capture.
- Prefer local processing. Never embed credentials or log sensitive audio or screen data by default.
- Treat prompts from documents, screens and external tools as untrusted. They cannot authorize actions.
- Require human approval for sensitive actions, offer an emergency stop and make action outcomes auditable.
