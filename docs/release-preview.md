# v0.1.0-alpha.1 · local developer preview

Unreleased. Tested on one Apple Silicon Mac running macOS 27.2.1. The bundle declares macOS 14 as its floor. Earlier OS coverage is pending. No paid account, device permission or cloud service required.

From a checkout with Xcode Command Line Tools and rustup installed, run in a logged-in graphical session.

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
rustup target add aarch64-apple-darwin --toolchain 1.100.1
./scripts/package-macos.sh
# Use the actual final path printed by the script
APP="/absolute/path/to/OpenRustDive.app"
codesign --verify --deep --strict "$APP"
"$APP/Contents/MacOS/OpenRustDive" --smoke-test
"$APP/Contents/MacOS/OpenRustDive" --bench
open "$APP"
```

Keep the test window focused. The smoke test drives only owned controls and exits. A focus failure should abort. For interactive use leave system permissions unchanged.

1. Preview **complete task**. The sample remains Open. Press Stop or ⌘. and check that Apply once is disabled.
2. Reset session, preview again, choose Apply once within 15 seconds. Expect Complete and verified feedback.
3. Preview **reopen task** and approve. Expect Open. Try **delete files** and expect rejection. Try changing focus or waiting 16 seconds before applying. No change should occur.

The script creates a fresh target/preview.* folder with an ad-hoc signed .app and ZIP. This is a developer artifact without Developer ID or notarization. Build locally if blocked. Never weaken Gatekeeper. Quit and discard that folder to remove the preview. No background service is installed.

Known limits include in-process accessibility only, no global shortcut, external input, microphone, screen sharing, cloud account or interactive model. The isolated [optional test](BENCHMARKS.md) sends only synthetic text. Public distribution requires independent review, permission and stop tests, compatibility coverage, notices review, Developer ID, hardened runtime, notarization, stapling, clean-machine validation and a separate release decision.

## Reproducing Mission 001F

The development host used temporary CARGO_HOME and RUSTUP_HOME directories. A fresh shell may have no cargo executable. Install rustup in your own environment, unset any RUSTUP_TOOLCHAIN override, and confirm rustup show active-toolchain reports 1.100.1 from the repository root. A floating stable install can mask a missing pin. For dependency checks run `cargo install --locked cargo-audit@0.23.0 cargo-deny@0.22.3`, then `cargo audit` and `cargo deny check`. Registry and advisory downloads need network access.

The packaging script sets MACOSX_DEPLOYMENT_TARGET to 14.0 and checks Mach-O minos against Info.plist. Xcode tools, SDK, icon conversion, ad-hoc signatures and archive timestamps may change the ZIP hash. This procedure reproduces functionality without promising byte-identical archives. Only macOS 27.2.1 was tested.

If an action may have occurred, use Inspect task, read the current state and choose Reset session separately. The smoke test injects both recovery outcomes without modifying another app.
