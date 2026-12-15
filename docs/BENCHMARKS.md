# Reproducible measurements · 2026-12-15

## Mission 001F · synthetic in-process fixture

Original Mission 001 at 3971b2d passed 15/15 Rust tests. Mission 001F passed 30/30 (24 core unit, 1 workspace integration, 5 provider). Native smoke and benchmark runs are counted separately.

Apple M2 Pro, macOS 27.2.1 arm64, Xcode 27.3, Rust 1.100.1 release. Run [the packaged executable](release-preview.md) with --bench in the foreground. Each iteration alternates the desired state, previews, confirms immediately, re-reads the AppKit accessibility value, sets a status string, previews the reverse and cancels it. Failures abort the run. Sorted nearest ranks 500 and 950. Offline, zero model tokens and zero provider charge.

| Native fixture, 1,000/1,000 verified | p50 µs | p95 µs |
|---|---:|---:|
| AX read and gate |2.208|2.375|
| Offline plan |0.041|0.042|
| Validation |0.083|0.125|
| Start to preview |2.417|2.625|
| Dispatch |1.500|1.666|
| Start to verified |8.541|9.041|
| Set status |1.500|1.625|
| Start to status |10.125|10.792|
| Cancel and reject |0.042|0.042|

Synthetic approval omits human delay. Status mutation excludes display refresh. Cancellation measures a synchronous state change plus a refused confirmation. Timer overhead matters at this scale. This does not measure a global shortcut or work under contention.

Cross-process computer-use latency and physical emergency-stop latency remain **unmeasured**. These numbers cannot establish either target. Compare only runs with the same host, build, warm-up and load conditions.

## Historical Mission 001 model transport and inference

The following is prior evidence, not a Mission 001F rerun. It combines loopback transport and full inference. Neither time to first token nor transport alone was recorded.

Use a trusted offline [llama.cpp b13327](https://github.com/ggml-org/llama.cpp/releases/tag/b13327) arm64 server and [Qwen2.5 0.5B Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/tree/9217f5db79a29953eb74d5343926648285ec7e67). Verify the model SHA-256 against 74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db. No model is distributed here.

```sh
llama-server --offline --no-webui --host 127.0.0.1 --port 8080 --model ./qwen2.5-0.5b-instruct-q4_k_m.gguf --alias qwen-fixture -c 1024 -np 1 -ngl 0 -t 4
# Separate terminal after checking the listening process
cargo build --release --locked --target aarch64-apple-darwin --bin ord-probe
for i in {1..12}; do
  target/aarch64-apple-darwin/release/ord-probe --allow-loopback compatible qwen-fixture
done
```

Local HTTP only, no WAN, four CPU threads, sequential requests, identical READY prompt, temperature zero, prompt cache reuse possible. Full response in ms, server startup excluded, first request included.

```text
306.408 34.466 35.978 37.421 31.308 33.766
27.739 30.402 32.114 33.045 31.161 31.167
```

12/12 exact READY, nearest ranks 6 and 12 give p50 **32.114 ms**, p95 **306.408 ms**. 38 reported tokens each, 456 total. Local provider fee $0, electricity and hardware excluded. Tiny sample. No assessment of planning quality or cloud speed.

## Next instruments and provisional goals

Record monotonic stage offsets and outcome codes only. Keep cold and warm series separate, report successes over attempts, disclose hardware, network and model, and calculate cost from dated input/output rates or report unknown. Measure capture and preprocessing separately (combined p50 ≤50 ms), transport setup and RTT, first token (p50 ≤500 ms), first complete schema-valid proposal, first validated action (p50 ≤1,000 ms), external dispatch (p50 ≤100 ms), rendered feedback, end-to-end verified completion, first audible sample (p50 ≤800 ms), physical stop through release (p95 ≤100 ms). These targets remain unverified. Add overload, revocation and dropped-frame counts before comparisons.
