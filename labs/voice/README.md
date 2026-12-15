# Alpha Voice for Apple Silicon

Independent Rust and AppKit experiment for [issue #12](https://github.com/ayhan-gurbangeldiyev/openrustdive/issues/12). The foreground Turkish conversation page uses Gemini 4 Live. The floating cursor and other providers are UI samples. No screen input, tools, Accessibility access or app control. The main product and its safety engine are unchanged.

## Build and contribute

Use macOS 14 or later on Apple Silicon, Xcode Command Line Tools and stable Rust with Clippy and rustfmt. From the repository root run

```sh
cd labs/voice
cargo fmt --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo audit
cargo deny check
bash bundle.sh
```

The last line printed is the local ad-hoc signed app path. Set APP to that path, then run

```sh
"$APP/Contents/MacOS/amber-demo" --verify
open -n "$APP" --args --voice
```

Verification uses synthetic data. No personal credentials or audio are required. The optional command below creates, reads and removes a unique dummy macOS Keychain item. Run it only on a development Mac with your consent.

```sh
cargo test --locked isolated_keychain_roundtrip -- --ignored
```

Please follow [CONTRIBUTING](../../CONTRIBUTING.md). Useful tests include interrupted playback, disconnects and unsupported device formats. Report OS, device class, build revision, steps and sanitized status only. Never post keys, transcripts, desktop images or recordings. Follow the [security policy](../../SECURITY.md) for sensitive reports.

## Optional live test

1. Choose a dedicated Gemini API project in [AI Studio](https://aistudio.google.com/apikey). Check [pricing and data terms](https://ai.google.dev/gemini-api/docs/pricing) before connecting. Prefer a project without billing for experiments if model access permits. Use headphones and synthetic conversation only.
2. Paste your own key into the secure field and choose **Anahtarı kaydet**. The field clears on submission. The check mark confirms a local item exists. Use **Kaydı kontrol et** on future launches. Remove a local copy with **Kaydı sil…** and confirm. Revoke compromised keys in AI Studio separately.
3. Choose **Türkçe sohbet** then **Bağlantıyı test et** to send only session setup to Google. It may consume quota. A successful setup closes the socket without requesting microphone permission.
4. **Onayla ve mikrofonu aç** is separate consent. Allow only this application. Say “Bana Türkçe bir soru sor.” Interrupt with “Dur, başka bir soru sor.” Continue without pressing anything. Choose **Oturumu durdur**, verify the system microphone indicator clears and check that the session stays stopped.
5. Repeat with microphone permission denied and with a network disconnect. Record failures separately. Desktop permission and model access are independent.

## Data and trust boundaries

The secure field writes to a dedicated non-synchronizing Keychain item. Only an explicit connection test or conversation requests its contents. A sensitive header goes to a fixed Google TLS endpoint without redirects. Rust clears designated key buffers on drop. Framework, clipboard and transport copies can remain. Never distribute a shared key. The preview does not sign into a Google account, import subscription sessions or manage billing.

The microphone streams continuously during a conversation, including ambient sound and silence. Google detects turn boundaries. PCM input is mono 16 kHz in 20 ms chunks. Responses use 24 kHz PCM. A server interruption invalidates queued playback. Local echo cancellation is pending. No intentional local recordings or transcripts. Provider retention and charges depend on the project. The five-minute session timer is not a spending cap. Stop cannot recall transmitted data or preempt a blocking OS dialog. There is no automatic reconnect. Closing or minimizing the window requests cancellation.

Review gates include native voice and consent tests, permission loss, denial and disconnect evidence, stable signing and independent security review. No distribution or automatic actions. A future screen milestone should begin with an explicit, user-selected test window and on-device preview without cloud upload. External actions require separate authorization, safety validation and a global stop.

See the [provider and identity plan](PROVIDERS.md) for contributor milestones.
