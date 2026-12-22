# Alpha Voice for Apple Silicon

Independent Rust and AppKit experiment for [issue #12](https://github.com/ayhan-gurbangeldiyev/openrustdive/issues/12). The foreground English and Turkish conversation page uses Gemini 4 Live. The floating cursor and other providers are UI samples. No screen input, tools, Accessibility access or app control. The main product and its safety engine are unchanged.

## Language

Auto follows the first macOS preferred language. Turkish selects Turkish and every other language falls back to English. Choose EN or TR on the Gemini setup page for a saved override. Auto restores the system choice. Switching clears unsaved secure fields. The voice path and game support both languages. Some older offline sample pages and menu entries remain in English.

See [the computer-use analysis and release gates](COMPUTER_USE.md). To preview Turkish without changing preferences, run the packaged executable with `--verify --preview-tr`.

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

## Agent mode (voice + screen + approved actions)

**Ajan modu** on the Gemini page (or the `--agent` argument) opens a small floating panel instead of the preview pages. The normal voice chat cannot see or control anything. It is the first end-to-end OpenRustDive loop:

1. **Speak.** One Gemini Live session streams your microphone, exactly like the voice page.
2. **See.** About once a second the main display is captured with ScreenCaptureKit (this app's own windows are excluded), scaled to at most 1280 px and sent as a JPEG frame. Unchanged frames are skipped.
3. **Act.** The model can call five tools declared in [`crates/agent`](../../crates/agent): `click`, `type_text`, `press_key`, `scroll` and `open_app`. Every call is validated, shown in the panel with an amber marker on the target, and runs only after you press **Onayla**. **Reddet** sends a rejection back to the model. Proposals expire after 30 seconds.
4. **Stop.** Esc anywhere, the Stop button or closing the panel ends the session, discards pending proposals and closes the stream.

*Auto-approve* skips the confirmation for ordinary actions in the current session. Quitting apps (⌘Q), ⌘Delete, opening Terminal or System Settings and multi-line typing still ask every time.

```sh
bash bundle.sh            # prints the app path
open -n "$APP" --args --agent
```

First run: open the app normally, save a Gemini key and choose **Ajan modu**. After **Başlat**, macOS asks for Microphone, Screen Recording and Accessibility. An ad-hoc signed bundle gets a new identity on every rebuild, so macOS may ask again after each `bundle.sh`.

Try: “Safari'yi aç ve arama kutusuna Rust yaz.” Screen content is sent to Google while the session runs, so close anything private first.

If nothing happens, check `~/Library/Logs/OpenRustDive/agent.log`. It records permission state, frame sizes, proposed action types with coordinates, and results. It never contains audio, images, typed text, transcripts or the key.

## Data and trust boundaries

The secure field writes to a dedicated non-synchronizing Keychain item. Only an explicit connection test or conversation requests its contents. A sensitive header goes to a fixed Google TLS endpoint without redirects. Rust clears designated key buffers on drop. Framework, clipboard and transport copies can remain. Never distribute a shared key. The preview does not sign into a Google account, import subscription sessions or manage billing.

The microphone streams continuously during a conversation, including ambient sound and silence. Google detects turn boundaries. PCM input is mono 16 kHz in 20 ms chunks. Responses use 24 kHz PCM. A server interruption invalidates queued playback. Local echo cancellation is pending. No local recording or transcript files. Game mode temporarily processes input transcription. Provider retention and charges depend on the project. The five-minute session timer is not a spending cap. Stop cannot recall transmitted data or preempt a blocking OS dialog. There is no automatic reconnect. Closing or minimizing the window requests cancellation.

Review gates include native voice and consent tests, permission loss, denial and disconnect evidence, stable signing and independent security review. No distribution or automatic actions. A future screen milestone should begin with an explicit, user-selected test window and on-device preview without cloud upload. External actions require separate authorization, safety validation and a global stop.

See the [provider and identity plan](PROVIDERS.md) for contributor milestones.

## Playback timing and key protection

Run `cargo test --locked uneven_network_trace -- --nocapture` to compare immediate playback and the 60 ms reserve on the same synthetic trace. The six 20 ms blocks arrive at 0, 40, 40, 80, 80 and 100 ms. With 10 ms device callbacks, immediate playback produced 20 ms of silence inside the response. The staged player started at 40 ms and produced no internal silence at 24, 44.1 and 48 kHz. This measures queue behavior only. The simulation does not measure network, model or hardware latency.

The player linearly interpolates between source samples. Short replies drain at turn completion. After the first packet, a partial buffer starts after up to 80 ms plus callback scheduling. Interruption invalidates the current chunk and staged samples. The live UI reports local prefill wait and queue depletion events during a server turn. Those events can include late turn markers. No audio is written to disk. Bluetooth routing, echo and long gaps still require real-device testing.

Saving uses add-only Keychain storage. An existing item requires explicit local removal before replacement. A masked field cannot erase the system clipboard or its history. Revoke a disclosed key at the provider before any further use. Rebuilding an ad-hoc signed app may trigger a fresh Keychain or microphone authorization prompt.

## Voice game and architecture

On the conversation page select **Voice game** or **Sesli oyun**, then explicitly enable the microphone. Say **right** or **sağ** four times, pausing between turns, to reach the star. **Left** or **sol** moves back and **reset** or **başa** resets. Input transcription is requested only for the game. The connection test sends the regular setup and no audio. The five-cell board accepts only a short, single completed input command. It ignores model text, tools and arbitrary sentences. Recognition mistakes can change the game only. The game does not interact with other applications.

- AppKit owns the windows, consent and stop controls. The Rust application uses objc2. No Python or TypeScript runtime is required.
- Core Audio via CPAL handles device samples. The network worker runs Tokio and a fixed TLS WebSocket. Connection time measures transport start to setup acknowledgement, excluding Keychain and microphone authorization. It is not conversational latency.
- The game consumes only transient [input transcription](https://ai.google.dev/gemini-api/docs/live-guide) in an opted-in session. The command accumulator is bounded to 48 bytes. Playback interruption discards partial commands. No transcripts are intentionally logged.
- Future computer use starts with a user-selected test window. No capture, OS input injection or cross-application actions are enabled. Keep future observation, proposal, approval and execution separate. Require a global stop, target revalidation and human review before allowing external writes.

## Provider artwork

Static identifiers from [Lobe Icons](https://github.com/lobehub/lobe-icons), distributed with the [MIT license](assets/lobe-icons-license.txt). Google AI Studio, OpenAI, Grok and Gemini use @lobehub/icons-static-png 2.13.0 for CoreSVG compatibility. Marks belong to their respective owners. The app ships these assets locally and does not request them at runtime. Display does not imply endorsement or availability.

See [device results and source comparison](DEVICE_RESULTS.md) for the opt-in silent hardware test and the separate ScreenCaptureKit fixture. The default voice app has no capture code enabled.

## Standalone Window Reader preview

On Apple Silicon with macOS 15.2+ and a Turkish system voice, run from labs/voice

```sh
app="$(bash reader.sh | tail -1)"
"$app/Contents/MacOS/window-reader" --verify-ocr
open "$app"
```

The OCR fixture reads only its own synthetic window. Run `"$app/Contents/MacOS/window-reader" --verify-overlay` to check the non-key, click-through panel and local command path.

Open **Dive** in the menu bar. The control window stays hidden until **Yazılı komut…** is selected. Try `yaz Merhaba` for a five-second note. Choose **Pencere seç** to select one non-sensitive TextEdit test window for up to 90 seconds. New lines appear at the bottom of the active screen. Use **Sesi aç** for optional Turkish speech, **Yazıyı gizle** to dismiss the current note and **Durdur** to end sharing. The menu title changes during capture. Do not grant Terminal screen access.

The local commands `oku` and `bul kelime` display the latest filtered lines or a matching line. They do not generate model answers. The overlay does not modify documents, inject input.

This separate binary uses local Apple Vision and Turkish speech. It does not connect to Gemini, read credentials or save frames. Close any other voice or recording sessions first to avoid acoustic disclosure. Text filters cannot reliably detect secrets. Never select a private window. This is text reading only, without visual reasoning or computer control.

For a scoped cross-process check, prepare a new TextEdit document with only “Bugün hava güneşli” and run `"$app/Contents/MacOS/window-reader" --textedit-test`. Select just that document. This diagnostic mode speaks only the exact fixture sentence and reports timing, match flags and lifecycle events without printing recognized text. Quit and reopen normally to read other text. The app selects the highest quality installed Turkish voice available through AVSpeech, requests full utterance volume and leaves the system volume unchanged.

### Local Turkish guidance preview

Select a non-sensitive window with a single visible “Kaydet” label. In the Dive menu, select **Mikrofonu aç / kapat** to request Speech and Microphone access for Window Reader. Speech uses on-device recognition only. A compatible installed Turkish recognizer is required. No API key is used. Choose **Sesi aç** for spoken replies. Microphone input pauses between turns and during spoken replies. **Durdur** ends both capture and listening. The session is limited to 90 seconds. Use headphones and avoid private surroundings.

Try “Ekranda ne var?” for filtered OCR lines or “Kaydet nerede?” for a temporary arrow. The guide matches text, without checking that an actual control exists. Keep the window visible, unobstructed and stationary. Do not rely on the pointer for sensitive actions. Duplicate labels, uncertain geometry and failed recognition can prevent guidance. Typed questions also work. No clicking or typing into other apps.

Run `open -n "$app" --args --diagnostics` for a temporary test panel with permission state and coarse audio activity. `--voice-support` checks recognizer capability without recording. Hardware and permission prompts require manual testing. An ad-hoc rebuild may require fresh approval.

Launch interactive tests using LaunchServices. Executing the inner binary from a development tool led to a TCC abort during authorization on the test Mac. Do not grant the host tool access. Use `open -n "$app" --args --diagnostics --self-guide` to isolate the picker from speech testing. This opt-in fixture observes a single synthetic “Kaydet” window belonging to the same process. It does not start the microphone automatically.
