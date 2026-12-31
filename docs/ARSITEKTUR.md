# Rust and Win32 architecture

[Home](../README.md) · [PRD section 8](../PRD-Zenlid.md) · [Data contract](KONTRAK-DATA.md)

The target architecture separates data from drawing. In Phase 0, the renderer receives replayable samples so that a CLI failure does not block rendering measurements.

## Extension for multiple agents

Keep one UI thread and one queue owner. Separate the host adapters, event normalization, parent session storage, card selection and visual transforms. Treat quota readers as independent sources. The next diagram shows the initial Claude path. New sources enter the same queue after normalization. There is no heavy process per card.

The [cross-host contract](RISET-AGEN.md) defines the identity of each layer. [Transitions](ANIMASI-KARTU.md) need at most three card planes and one temporary visual. [Media](MUSIK-DAN-LIRIK.md) has its own generation number so that switching agents does not reset the audio. Do not pass song metadata to agents.

## Process boundaries

| Component | Responsibility | Boundary |
| --- | --- | --- |
| `zenlid-core` | Event reduction, time, data selection, logical layout, springs | No Win32, I/O, implicit system clock, or UI dependencies |
| `zenlid-app` → `zenlid.exe` | Window, DirectComposition, Direct2D, DirectWrite, workers and storage | One owner of the UI state. Does not wait for the CLI, the network or large files on the UI thread |
| `zenlid-hook.exe` | Select stdin fields, send them to the pipe, exit immediately | Passive mode does not store the payload. Neutral output that matches the host and event type |
| `zenlid-settings.exe` | Validation and updates of the per-user configuration from v0.1 | A separate process that may receive focus after the user opens it |
| `zenlid-setup.exe` → `Zenlid-Setup.exe`, `uninstall.exe` | Install, update and uninstall for one user (K51) | No admin rights. The files are carried at the end of the exe. All files are replaced together or rolled back. The notch runs it only after the hash matches |

```mermaid
flowchart TD
    CLI["CLI /usage"] --> Probe["Limit worker"]
    Host["Local Claude Code"] --> Hook["Passive helper"]
    Hook --> Pipe["Pipe receiver"]
    Windows["Windows media and audio"] --> Media["Media worker"]
    Probe --> Queue["Event queue"]
    Pipe --> Queue
    Media --> Queue
    Demo["Phase 0 fixture"] --> Queue
    Queue --> Reduce["State on the UI thread"]
    Reduce --> Layout["Layout in DIP"]
    Layout --> Scene["Drawing and composition"]
    Layout --> Region["Region for clicks"]
```

## Life cycle

1. Apply Per-Monitor V2 DPI awareness before creating a window. Take a per-user mutex. A second instance asks the primary instance to open the panel, then exits. Test recovery after the old process dies.
2. Read the small configuration and the valid cache. If they are corrupt, show the default state. Build the first frame without waiting for the network or the CLI.
3. Create a borderless popup with `WS_EX_TOPMOST`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`, `WS_EX_NOREDIRECTIONBITMAP`. Show it without activation. Use `SWP_NOACTIVATE` when changing the position. Test `WM_MOUSEACTIVATE` with `MA_NOACTIVATE` so that clicks are still processed.
4. Connect the composition surface, schedule only the active workers, then wait for a message or the nearest deadline. On shutdown, cancel operations, release handles and callbacks, then free GPU resources on the thread that owns them. Shutdown must not produce a permission decision.

## Drawing path

- Use a D3D11 device with BGRA support. Build the Direct2D device from DXGI and the DirectComposition target on the HWND. Test a two-buffer composition swap chain with the `B8G8R8A8_UNORM` format, premultiplied alpha, `FLIP_SEQUENTIAL` and `STRETCH`. Treat it as the measurement baseline.
- Compute one geometry snapshot in DIP. Derive the pixel coordinates for rendering and the region from the same snapshot. Consider a buffer large enough for the panel bounds during transitions so that it is not reallocated every frame. Measure RAM and clipping before settling on a strategy.
- Clear to transparent, draw the shape and text, then present and commit the visual changes that are needed. Separate the ring visual so that its 30 fps rotation does not redraw the whole panel. Cache text layouts by text, font, width and DPI. Limit the cover cache.
- Use a region that matches the actual silhouette. After `SetWindowRgn` succeeds, the system owns that region. If it fails, release the handle that the application still owns. Apply it only when the pixel geometry changes. Test click-through to another process for real, including during transitions.
- When the DPI or monitor changes, cancel the old pointer tracking, compute the new anchor, recreate resources for the scale, set the region and present a new frame. When the device is lost, stop presenting, recreate the resources and keep the logical state. Avoid retries without a delay.

## Time and target changes

For one dimension with a fixed target during one step, use the exact solution of a damped spring below critical damping. The response convention must be locked so that tests are consistent. Use seconds, and velocity in DIP per second.

```text
w = 2π / 0.38
a = 0.82 * w
b = w * sqrt(1 - 0.82²)
d = x - target
q = (v + a*d) / b
e = exp(-a*dt)
c = cos(b*dt)
s = sin(b*dt)
x_next = target + e * (d*c + q*s)
v_next = e * (v*c - (a*q + b*d)*s)
```

When the target changes in the middle of an animation, evaluate up to the time of the change with the old target, keep the position and velocity, then switch the target. Use monotonic time. For calendar durations and resets, store absolute time. After resume, recompute the deadlines without replaying all frames.

**Test proposal**: stop the animation when the difference in every dimension is < 0.1 DIP and the velocity is < 0.5 DIP/second. Set the position exactly to the target and zero the velocity. Test the values at 60, 100 and 165 Hz using an identical total time.

## Queue and background work

| Source | Priority and strategy | Behavior when the source stops |
| --- | --- | --- |
| Permission, Stop, SessionEnd | Ordered per session. Separate from visual samples that may be merged | Do not send a decision. The host stays in control |
| Quota | One active probe. Merge triggers and assign a generation number | Cache according to age. Old results do not overwrite a new generation |
| Sound level and position | Keep the last relevant sample | Stop the animation and return to the fallback |
| System | At most one fetch per second while the page is visible | Cancel the schedule when the page is closed |
| Configuration | Read in a worker, validate before applying the snapshot | Keep the last valid snapshot while a write is in progress |

Use a bounded queue with an anonymous overflow counter. When it is full, drop old visual samples first. The hook receiver must not wait for UI capacity without a limit. If the status may be incomplete, ask the user to check the host.

## Comparison plan

If the private working set exceeds the budget, separately measure the empty window, surface, text, ring, worker and cache conditions. Compare the baseline with software Direct2D and `UpdateLayeredWindow` using the same size, scale and duration. Keep the native renderer and report the difference against the [optimization targets](PERFORMA.md). There is no automatic stack change.
