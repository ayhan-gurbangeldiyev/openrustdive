> Archived research. Outside the active development and release cycle. Reconsider only after a successful macOS release.

# Windows feasibility | research only

The current Windows runner checks portability of core and the CLI. It has no Windows desktop implementation.

| Boundary | Proposed binding and failure behavior |
|---|---|
| Observe | [UI Automation](https://learn.microsoft.com/en-us/windows/win32/winauto/entry-uiauto-win32) on a dedicated COM worker. Match process, window, runtime ID, control type and generation. Reject IsPassword, unavailable properties and stale elements before reading content. Prefer Invoke and Value patterns. |
| Vision | [Windows Graphics Capture](https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/screen-capture) picker for one window and D3D frame pool. Stop on closure, resize or permission loss. Recompute per-monitor DPI and redact before analysis. |
| Input | [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) only after explicit authorization and foreground recheck. Respect UIPI. Reject elevation and secure desktops. On partial writes halt and release owned input. |
| Voice | [WASAPI](https://learn.microsoft.com/en-us/windows/win32/coreaudio/wasapi) shared mode. Bound ring buffers, negotiate channel format and stop on device changes. |
| Credentials | [Credential Manager](https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credwritew) per-user, provider-scoped target names and explicit deletion. No reading other apps' entries. |

Reuse Session, capability registry, policy and metric,n,p50_us,p95_us output unchanged. First deliver a synthetic task window, identical negative cases and foreground-loss tests on a standard account. Then verify global stop under worker stalls, multiple displays and keyboard layouts before enabling external input. Require signed distribution review separately.
