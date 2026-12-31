# Technical references

[Home](../README.md) · [Decisions](KEPUTUSAN.md)

Documentation check for the draft of 27 December 2026. Online pages can change. Record the installed version when running experiments.

## Visual references

- The [WacOS README](https://github.com/renzyxreal/WacOS) mentions an optional Dynamic Island in a broader shell project. Zenlid limits its scope to the notch.
- The [WacOS license](https://github.com/renzyxreal/WacOS/blob/main/LICENSE) restricts reuse. Write your own implementation and assets. The analysis of the Claude module is kept separate from the visual review.
- Screenshots sent by the user serve as a reference for information placement. This package does not bundle assets from the reference app.

## Claude Code

| Reference | Relevant information | To be proven on the device |
| --- | --- | --- |
| [CLI reference](https://code.claude.com/docs/en/cli-reference) | Print, stream-json, safe mode and session persistence | Support for combined flags, time and cost |
| [TypeScript SDK](https://code.claude.com/docs/en/agent-sdk/typescript) | SDKAssistantMessage and SDKUsageReport are conditional. The experimental report type is available in SDK 0.3.273 and later | Actual shape of the CLI stream and meter availability. The SDK version number is not the CLI number |
| [Status line](https://code.claude.com/docs/en/statusline) | Optional windows and reset in Unix seconds | Appearance after the first response and compatibility with an existing status line |
| [Hooks](https://code.claude.com/docs/en/hooks) | Exec form with args, PermissionRequest, delayed notification and Interrupt from CLI 2.1.335 | Hosts and versions that receive events, and the decision order |
| [Desktop](https://code.claude.com/docs/en/desktop) and [settings](https://code.claude.com/docs/en/settings) | Local environment, configuration profile and settings scope | Profile isolation and local Desktop events |
| [Project instructions](https://code.claude.com/docs/en/memory) | Importing instruction files with @ | Confirm that the repo instructions are read |

Before distribution, review the [Claude Code terms](https://code.claude.com/docs/en/legal-and-compliance) and [model pricing](https://platform.claude.com/docs/en/about-claude/pricing) again. Do not lock in rates from a sample screenshot.

## Microsoft

- [Rust on Windows](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup) for the toolchain and MSVC prerequisites.
- [Extended window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles), [SetWindowPos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos) and [SetWindowRgn](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowrgn) for passive windows, position and region. Verify click behavior on a real machine.
- [CreateSwapChainForComposition](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgifactory2-createswapchainforcomposition) for the swap chain creation requirements. Performance still needs to be measured.
- [Named pipe security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights) for access checks and explicit descriptors.
- [Media session](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession), [ISimpleAudioVolume](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nn-audioclient-isimpleaudiovolume) and [IAudioMeterInformation](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudiometerinformation) for separating transport controls, volume and the meter.

## References to review when a feature starts

Check [Open-Meteo](https://open-meteo.com/en/terms) and [LRCLIB](https://lrclib.net/docs) for availability, attribution, privacy, storage and commercial use before activation. Do not assume that API access automatically grants the right to redistribute content.

## Research additions 1.5 · 27 December 2026

- [Agent research](RISET-AGEN.md) lists direct references to Codex Hooks, App Server, Desktop Windows, Claude Code, Antigravity, Gemini CLI, GitHub Copilot and the portable hook format.
- The [card switching design](ANIMASI-KARTU.md) refers to DirectComposition and Windows motion preferences. The durations and layers are UX hypotheses.
- [Music and lyrics](MUSIK-DAN-LIRIK.md) contains references for Windows Media Control, official Spotify policy and guidelines, and the LRCLIB documentation. The terms must be checked again before distribution.

## Additions 1.6

- [Claude implementation in WacOS](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs) and [notes per function](WACOS-CLAUDE.md).
- [Claude Code Agent View](https://code.claude.com/docs/en/agent-view) as a candidate for session reconciliation and [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) as an option for watching local changes.
- [Nusa help center](https://nusalabs.app/help/) as a behavior reference. The 15 MB figure is the owner's input for formulating the [performance target](PERFORMA.md).
