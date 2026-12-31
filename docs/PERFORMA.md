# RAM, CPU and animation protocol for Windows 11

[PRD](../PRD-Zenlid.md) · [Testing](PENGUJIAN.md) · [CSV results sheet](benchmark.csv) · [Findings](temuan.md)

**Native measurement results** are recorded in the [findings](temuan.md). The 15 MB figure comes from the owner's observation of Nusa. The [Nusa guide](https://nusalabs.app/help/) gives context on rendering when there is motion. There is no evidence yet that confirms the version, memory column, active features, length of use and process scope in that observation. Do not state that Nusa always uses 15 MB or that Zenlid is certain to reach it.

## 1. Two different decisions

**B01–B03** are the initial criteria retained from the PRD. Measure the main process. **O01–O06** are the proposed optimization targets, with the total of all additional Zenlid processes as the comparison figure. Record the results of both. Passing B01 with 22 MB still leaves a gap of 7 MB to O01 if there are no additional processes. This example is only a calculation.

| ID | Constant load during the measurement | RAM | CPU |
| --- | --- | --- | --- |
| B01 | Notch at rest, no active audio or agents | < 30 MB | < 0.5% |
| B02 | One agent with an active 30 fps indicator | < 35 MB | < 1% |
| B03 | Agents panel open | < 60 MB | < 3% |
| O01 | Notch closed, clock static between minute changes, passive listener active | ≤ 15 MB | < 0.1% |
| O02 | Music, 22 DIP cover, indicator running, no agents | ≤ 20 MB | < 0.3% |
| O03 | One agent working with a ring, no music | ≤ 20 MB | < 0.3% |
| O04 | Three agents, automatic rotation every 4 seconds, no music | ≤ 25 MB | < 0.5% |
| O05 | Three agents running behind the local lyrics panel, music and timeline active, rotation held | ≤ 30 MB | < 1% |
| O06 | Agents panel open with three sessions, quota, clock and music | ≤ 40 MB | < 2% |

**Additional test X12** combines the closed notch, three agents and music. Measure 20 changes at 165 Hz. Report CPU spikes, memory and smoothness. This test complements O04 and O05, which separate the sources of load.

## 2. What is counted

- Use Windows Performance Monitor, `Process / Working Set - Private` and `ID Process`. Record raw bytes, 1 MB = 1,000,000 bytes. Also record the total working set and private bytes separately when tracing a spike. The three are not interchangeable. GPU memory, DWM and shared DLLs are reported separately where relevant.
- The RAM in the table is the sample at minute 60. To avoid misreading a single point, report the median, p95 and peak of the last 300 seconds and the peak of the whole run. Keep the startup peak and the CLI refresh peak. Avoid artificial working set trimming, restarting just before the measurement, or silently turning features off.
- CPU is expressed as a percentage of machine capacity. Calculate `100 × Δ(user_seconds + kernel_seconds) / (Δwall_seconds × logical_processors)` over the last 300 seconds. If the tool already gives a percentage of the whole machine, use it directly. On a 12-thread machine, 3.6 seconds of CPU over 300 seconds is 0.1%. Do not round before comparing.
- The **main** group uses the PID of zenlid.exe. The **additional** group covers processes started specifically for Zenlid, for example helpers, Settings when open, the quota CLI and a dedicated App Server. Report the **total** as the sum at the same timestamp. CPU includes short-lived processes that have already stopped. Do not add up peaks that occur at different times. Use process recording with sufficient resolution for short probes, or mark that the peak was not captured.
- Claude, Codex, the IDE and players that the user already started are included in the system baseline condition. Separate the increase in load by repeating the same scenario with Zenlid off. If there are shared processes that cannot be attributed, note the limitation.

## 3. A repeatable procedure

1. Record the commit, Windows build, CPU, logical threads, GPU and driver, RAM, scale, resolution, refresh rate and power mode. Use the x64 release, without a debugger. Also record the host, adapter version, use of synthetic or real data and refresh policy. Close the HTML preview tool when testing native.
2. Run the baseline condition and measure it. Restart the build for each independent run. Turn on only the components set by the scenario. Use fixtures first, then repeat with an approved host. Repeat O01 after opening and closing the panel so that any leftover cache becomes visible.
3. Record at least 60 minutes at a 1-second interval per run. Take three runs per scenario. If all three runs meet both figures, mark it as passed. Record any limit exceeded, even in a single run. Anything not measured keeps the status not yet tested.
4. For refresh rates and size changes, repeat opening and closing 30 times on 60, 100 and 165 Hz monitors. The adaptive targets are 60, 50 and 55 fps respectively. Record the p50, p95 and p99 present intervals during movement, the number of frames that stutter against the target interval and whether the title shifts. Rendering of the 30 fps indicator is separate from transitions.
5. Save a summary of the results per run to [benchmark.csv](benchmark.csv), one row for each of the `main` and `total` scopes where needed. Attach the environment and decision to the [findings](temuan.md). Once a release candidate is available, check the growth of memory, handles and worker count after 24 hours.

### Running the v0.1 synthetic load

Close Zenlid first. From the repo root, use PowerShell after building the MSVC release. Each output directory must be new.

```powershell
foreach ($id in 'B01','B02','B03') {
    .\tools\Measure-NotchIdle.ps1 -Scenario $id -Seconds 5 -OutputDirectory "$env:TEMP\zenlid-$id-$([guid]::NewGuid())"
}
```

Five seconds only checks the measurement path. For a full measurement, replace `-Seconds 5` with `-Seconds 3600 -Runs 3`. `B01` shows the clock without active sessions, `B02` one working session with the ring and Windows animations active, `B03` the Agents panel with six sessions. All three use the native renderer without accounts, a music player or CLI processes. Do not equate the results with a real host load. `workload_mismatch` means the app did not confirm the requested load. `primary_fullscreen` is a classifier label, not a verification of another app's mode.

## 4. If O01 misses its target

| Experiment order | Compare | What to look for |
| --- | --- | --- |
| 1 | An empty process, then a passive window | The minimum for the process and window |
| 2 | A 440 × 32 surface against a 540 × 304 panel | A large surface not released when the panel closes |
| 3 | Text, icons and ring one at a time | Glyph cache, font fallback and timers that still wake the UI |
| 4 | Passive hook, then quota with a separate CLI | Listener cost compared with the spike when fetching figures |
| 5 | Music, rapid song changes and local lyrics | A decoder keeping large sources, stale covers, an unbounded queue |
| 6 | DirectComposition and a software Direct2D comparison with UpdateLayeredWindow | Trade-offs in RAM, CPU, frames and transparency accuracy at the same DPI |

For two 32-bit BGRA buffers at 150%, 440 × 32 DIP becomes 660 × 48 × 4 × 2 = 253,440 bytes. A 540 × 304 DIP panel becomes 810 × 456 × 4 × 2 = 2,954,880 bytes. That is only the raw pixel size. The driver, padding, surface duplication, cache, heap and memory mapping determine the actual figure. Do not equate the pixel calculation with the private RAM of the process.

**The initial choice** is one Rust UI process, Settings alive only while open, events instead of a fast polling loop, a cache of one active cover and one temporary decode, and no WebView in the overlay. When nothing changes, target zero repeated presents. The clock may still refresh once a minute. While hidden because of fullscreen or idling, a 50 ms timer only reads the cursor position; the hidden notch does not draw. When the screen is off or the system is suspended, this timer also stops. Measure first before replacing the renderer.
