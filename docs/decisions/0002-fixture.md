# 0002 · Test a reversible operation before expanding permissions

Proposed for review · 2026-12-15 · follows [0001](0001-workspace.md)

A metadata workspace has no reason to install a web runtime or a permanent service. We need native focus, typed input, readable accessibility state and a visible stop control.

Choose AppKit through objc2. A single window gives enough feedback and NSStatusItem remains possible later. Restrict FFI to the native adapter. GPUI offers a GPU scene graph and custom rendering at the cost of another rendering stack and accessibility integration. egui is portable but adds a renderer and native semantics work. A webview adds a second UI language. Reconsider on evidence from the Windows fixture.

Use Rust 2024 and pin 1.100.1. Commit Cargo.lock. Keep the core free of Apple types, networking and unsafe code. Isolate experimental HTTP without TLS in a loopback-only probe. Keep the native app offline. There is no remote HTTP option. Require a TLS and privacy review before introducing one.

The cost is a separate UI adapter per platform and no evidence yet about cross-process permissions. Do not infer external safety from in-process timing. A helper-process test and stop-under-load measurements gate that transition.
