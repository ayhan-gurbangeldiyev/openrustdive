# Voice providers and identity

Proposed contributor plan for #12. Only Gemini has a working setup path in this lab. On an Apple Silicon Mac the local app confirmed a Gemini Live setup acknowledgement with the microphone off. That observation does not establish audio quality, billing, key rotation, or the identity of the user.

## Personal use first

Keep local use account-free. Each user selects one provider and their own API project. Usage is attributed to that project, which might be funded by an individual or an organization. Show the destination, microphone state and a stop control at all times during streaming. Require explicit consent to start. Never switch providers after a failure. A switch must stop the old connection, discard audio and require fresh consent. Never forward the previous conversation or credentials to another provider.

| Path | Authentication and transport | Next contribution |
| --- | --- | --- |
| [Gemini Live](https://ai.google.dev/gemini-api/docs/live) | Personal project key via Keychain and TLS WebSocket. [Ephemeral tokens](https://ai.google.dev/gemini-api/docs/ephemeral-tokens) for a future hosted tier. | Validate Turkish speech, interruption, denied permission and provider disconnect. |
| [Grok Voice](https://docs.x.ai/docs/guides/voice) | Planned WebSocket adapter. Use a separate project, provider-specific credentials and short-lived tokens for hosted clients. | Add synthetic tests for session negotiation, server voice detection, interruptions and format conversion before network access. |
| [GPT-Live](https://developers.openai.com/api/docs/guides/realtime-websocket/) | Planned WebRTC evaluation. Keep hosted project credentials on a trusted service. Evaluate Realtime separately. | Verify native transport dependencies, supported client authentication and Turkish turn-taking before enabling a connection. |

Share only the device layer, session cancellation and playback generation counters. Keep protocol events, sample rates, usage units and errors provider-specific. Reject tools, images and non-audio output. Do not infer costs from another provider's rates. Compare first response and interruption latency with identical synthetic prompts before choosing defaults. Report sample counts, failures, p50 and p95.

## Identity and billing

[Google Developer Program benefits](https://developers.google.com/profile/help/benefits) can fund eligible Gemini API use after activation and assignment to a billing account. [Prepayment conditions](https://developers.google.com/profile/help/faq) apply. [ChatGPT and OpenAI API billing](https://help.openai.com/en/articles/8156019) are separate. Never collect subscription cookies, browser sessions or authenticator codes.

If hosted accounts become necessary, use a system browser and [authorization code flow with PKCE](https://developers.google.com/identity/protocols/oauth2/native-app). Validate state, issuer, audience, nonce and expiry before starting an app session. Login alone grants no voice quota. The operator pays for hosted usage, so enforce per-user limits before issuing scoped short-lived sessions. Keep the broker self-hostable. Require review of provider terms and data handling before offering any hosted service.

Do not collect ID documents, selfies or voiceprints for personal voice sessions. If a future regulated service requires identity verification, first document jurisdiction, necessity, retention and deletion. Prefer a dedicated verification provider returning a signed, expiring verification status and opaque reference. Validate its signature and prevent replay. Keep identity data out of prompts, logs, GitHub and the local voice engine. No hosted account, identity check or billing service exists in this prototype.
