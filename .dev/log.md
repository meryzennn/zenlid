# Development log

Short notes for continuing the work. The full evidence is in the [findings](../docs/temuan.md).

## 28 December 2026 — P0-04 / U04 · Drag during a new notice

- The old click is canceled when the pointer leaves the banner. If a new notice arrives in the middle of a drag and the pointer then returns, the Music tab and both requests stay intact. A new click can open Agents. RTK: workspace format, app Clippy, 12 tests, release build and startup test passed. The first two prompts were not used for permissioned actions.
- Empty Agents matches frame 12: panel 540 × 234 DIP; a 96 DPI release screenshot via Orca shows the ring, title, helper and footer centered. HWND region 540 × 234 px at offset (11, 0); the header is `Demo offline` because the listener is deliberately absent. `--empty-preview` opens an empty panel without a listener; `--idle-preview` stays compact for measuring B01. Format, app Clippy, startup test and release build passed. The 5-second idle measurement is valid (6 samples, zero unexpected shapes), not B01.
- U02: on the compact release HWND, the center/top points hit the notch and the two bottom corners fall outside the hit-test region. Pointer and focus stay the same. There has been no physical click to a background application yet.
- W01: on two active monitors, the release HWND with `--idle-preview` is on the primary `DISPLAY1`; the second monitor `DISPLAY2` is at negative coordinates. Foreground and pointer did not change; the preview was closed via a message.
- H04: the Claude helper now uses a QPC counter that is monotonic across processes; the field and `docs/KONTRAK-DATA.md` no longer imply Unix milliseconds. Format, workspace Clippy, all workspace tests (11 app, 1 app startup, 26 core, 5 hook, 1 hook startup), the MSVC release workspace build, the release app smoke test, and `cargo doc --locked --workspace --no-deps` passed via RTK.
- Document statuses were aligned: Phase 0 active, v0.1 not started; the P0-02–P0-06 summaries now match the recorded evidence. The `at` example also uses a QPC counter fixture, not Unix milliseconds. Documentation changes only; no tests were rerun.
- Rust stable MSVC 1.101.0 was installed in `D:\Rust`; `CARGO_HOME` and `RUSTUP_HOME` are set to it, and the user PATH points to `D:\Rust\cargo\bin`. Rustfmt, Clippy, Cargo and rustc were verified. The temporary bootstrap on C was cleaned up.

## 28 December 2026 — P0-04 / W03 · Explorer

- `TaskbarCreated` restores the position and topmost state on the primary monitor without taking focus or disturbing the tab, pin and queue. The synthetic signal and the launch of a second instance passed on the Windows release through RTK. Explorer was not restarted.

## 28 December 2026 — P0-04 / W03 · Suspend and resume

- The notch stops on suspend, checks the primary monitor again on wake, and does not appear if the screen is still off. Notices that are still waiting and the last tab stay stored. The measurement tool records `system_suspend`. Everything was tested with synthetic notifications through RTK; physical sleep has not been tested.

## 28 December 2026 — P0-04 / W03 · Renderer recovery

- A recoverable graphics device error triggers one redraw attempt after 250 ms without resetting the tab, pin or queue. Native verification of three synthetic errors and the release build through RTK passed. Not yet tested with a real GPU reset, sleep or Explorer restart.

## 28 December 2026 — P0-04 / U05 · Long titles

- Titles that do not fit are cut with a DirectWrite ellipsis. Seen on the closed notch and the Music panel with a synthetic title. RTK: 12 app tests, Clippy, release build and smoke test passed. Windows text scaling has not been tested.

## 28 December 2026 — P0-04 / U05 · High contrast

- The notch follows the system colors when Windows enables a contrast theme. Switching between light, dark and normal was verified through synthetic palettes on the native window. RTK: 11 app tests, Clippy, release build and smoke test passed. Large text scaling and theme changes through Settings have not been tested.

## 28 December 2026 — P0-04 · Panel header

- Agents shows the total number of sessions across pages. The pink audio icon in the demo opens Music and keeps the pin and queue. The Claude preview does not show the audio shortcut. Native verification, 10 app tests and the release build through RTK passed.

## 28 December 2026 — P0-04 · Scrolling

- Leftover wheel steps disappear after a 250 ms delay. A list that shrinks in the middle of a gesture does not switch tabs. The release build, 10 app tests and verification of four synthetic sessions through RTK passed. There was no long measurement or account access.

## 28 December 2026 — P0-04 · Permission navigation

- The demo and Claude banners open Agents without changing the queue. The click is canceled if the top session changes before the mouse button is released. The release build and native verification through RTK passed. There was no account probe.

## 28 December 2026 — P0-05

- When Windows animation effects are turned off in the middle of a rotation, the notch keeps the last readable card; the shape reaches its target immediately and the ring becomes static.
- The new release build and native smoke test through RTK passed. The preference change was simulated in the application; the Windows settings stayed the same. The long B01 remains postponed.

## 28 December 2026 — P0-04 / U01

- Hover keeps the 200/400 ms deadlines when the display layout changes while the pointer is still on the same side of the notch shape. The simulated clock test and the release window test through RTK passed; there was no long measurement or change to the display settings.

## 28 December 2026 · 07:02 WIB — P0-02

- The native demo **Agents › Test limits** shows six Claude meter scenarios. The panel, closed card, pin and queue were checked at 96 DPI. There was no account probe.
- A new release build is available. The long measurement remains postponed. Use RTK for terminal commands according to `AGENTS.md`.
- The summary of the `Test-UsageReport.ps1` tool distinguishes partial, unavailable and corrupt data. Nine synthetic scenarios passed through RTK. There was no account probe or change to the executable.


## 28 December 2026 · 06:49 WIB — P0-06 continued

- The batch at `1687438` with build `2ed8d928fdd342db…` stopped at 06:50 WIB after 52 seconds. The notch was hidden at the 53rd sample. The cause was not recorded. There is no valid run from this batch and no process still measuring.
- The partial results are in `$env:TEMP\zenlid-b01-20261228-t4jf2dm8\B01-01`. The tool now records the interruption reason in `summary.json` for the next run. Do not repeat the three hours of measurement without the owner's approval.

P0-04 / W02: the full screen detector was tested directly on two monitors without taking focus. Real foreground events still need to be checked. The new release build `5df7b9a256eb44a8…` passed the five-second tool test. There is no one-hour measurement on this build yet.

P0-06: the measurement tool closes its own preview if preparation fails and does not touch a preview that is already open. Five short scenarios passed through RTK. There was no new build or long measurement.

## 28 December 2026

### Done

- Passive Claude preview: permission queue, durations, ended sessions and subagent permissions on the parent card.
- Hooks were tested with Claude Code 2.1.358 in the test profile: working, permission approved, permission denied, two sessions and a subagent.
- Hook events that arrive late are no longer lost. The helper waits at most 250 ms. This limit is still a proposal in the PRD.
- The panel content no longer shifts diagonally while opening. The window has a fixed size, and only its shape moves.
- Frame scheduling was fixed at 165 Hz. Missed refreshes while opening dropped from 15.9% to 7.0%. Not remeasured since the window was given a fixed size.
- The notch follows display scale changes. 100, 125 and 150% have been tested.
- Owner's decision K20: the notch appears only on the primary monitor.

### Repo status

- All work up to this log has been pushed to `origin/main`.
- The last CI run confirmed green is `fef2d7d`. The commits after it only change notes.

### Stopped

- The idle RAM and CPU measurement (B01) was stopped after 271 samples, about 4.5 minutes, because the PC was about to be shut down. It does not count as a run.
- The measured build has a SHA-256 starting with `2ed8d928fdd342db`. The valid run B01-01 used an old build, so the plan is to repeat it as 3 × 60 minutes on one build.

### Continue from here

1. Repeat B01 when the PC can be left alone. The screen must stay on and there must be no full screen application. Command per run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File tools\Measure-NotchIdle.ps1 -Seconds 3600 -OutputDirectory "$env:TEMP\zenlid-b01-1"
   ```

   Change the folder name for each run. The script does not prevent the PC from sleeping.
2. Claude Desktop (P0-02 and P0-03) is waiting for a dedicated Windows test account.
3. Not yet tested: Esc while Claude is writing, `Notification` after a permission has been left alone for a long time, `StopFailure`, swapping or unplugging monitors, and 60 and 100 Hz displays.
4. Phase 0 is not finished. Do not start v0.1 before the exit criteria are proven and the owner agrees.

### Environment

- `cargo` is not in the PATH of this session. The stable MSVC toolchain is in `D:\Rust\cargo` and `D:\Rust\rustup`; the checks were run with explicit paths.
- The test hooks are still installed in the profile `%LOCALAPPDATA%\Zenlid\test\67a9b954df464d34ba8464094ce48f6d`. The main Claude configuration was not changed.
- The primary monitor scale is back to 100%.

### Frame 12 UI corrections

- The empty state ring now uses the gray accent and thickness from frame 12; the empty title shows `Agents · 0` inline. The release screenshot was checked through Orca; the preview was closed after the capture.
- `cargo fmt --all -- --check`, app Clippy, startup test (1) and release build passed.
- The footer uses a 36 DIP pill, a `#171719` background and a `#2B2B2B` inset active tab; Agents/Music and the debug actions remain.
- The release screenshot matches visually. Pointer clicks were not tested because Orca needs to bring the app to the foreground.
- The header stays `Demo offline` because the preview does not run a listener. Full navigation is still in the v0.1 scope, not Phase 0.
- The workspace gate passed: fmt, Clippy, 44 tests, release build. Host/Desktop evidence, click-through, 165 Hz and the one-hour B01 are still missing.
- The request for the full frame 12 was accepted; the v0.1+ tabs have not been started because the Phase 0 gate has not passed.

### Adaptive pacing and automatic gate

- P0-05: shape and card transitions are limited to 75 fps with an adaptive interval; a 165 Hz monitor targets 55 fps. The ring stays at 30 fps.
- P0-02/P0-03: the synthetic parser, pipe, and passive helper passed. P0-04: the release window opens and closes with a fixed anchor, click-through corners in the Win32 hit test, and without taking focus.
- Format, targeted Clippy, 21 tests and the release build passed. B01, account probes, and long performance measurements were not run. The Desktop gate and the visual assessment remain postponed.

### P0-03: late subagent events

- `Interrupt` and a new prompt now bound subagent events by the helper counter. Old events no longer revive a notice; valid events within the active turn are still accepted.
- RTK: format, core Clippy, 21 targeted tests and the release build passed. Nine synthetic helper processes tested profile isolation and notice transitions on the release window; all exited 0 without output. Claude and B01 were not run.

### P0-03: synthetic notice latency

- Over 12 synthetic events, the notice text was visible in a median of 181.7 ms, maximum 184.0 ms, from the helper launch. The helper exited within a maximum of 24.8 ms without a pipe and 18.3 ms with an active pipe, 12 samples each.
- There were no code or configuration changes. The preview was closed. This is not a measurement of real host latency; H04 and B01 have not passed.

### P0-05: missed frame slots

- The UI no longer chases frame slots that have already passed. The scheduler tests cover the one-interval boundary, delays above it, and a 200 ms pause.
- Format, app Clippy, six targeted tests, and the release build passed through RTK. Native transitions keep the anchor and focus. There was no present/CPU measurement or B01.

### P0-04: release recovery without disturbing the desktop

- Five synthetic events came in through the release helper while the preview was hidden. The pending request appeared after resume; the request that was already finished was not replayed.
- A display change message returned the preview from the second monitor to the primary monitor without taking focus. The preview was closed; there were no code, power, or monitor setting changes, and no B01.

### P0-04: frame 12 footer

- The `--empty-preview` pill was centered, with Agents/Music icons and labels. `Exit preview` is separate and the demo controls remain available in Demo mode.
- The release screenshot and synthetic navigation were checked. Format, app Clippy, startup test, and release build passed through RTK. The preview was closed; B01 was not run.
- The `--empty-preview` header was tidied up. Empty Music uses the same height as Agents, without fake playback controls. The Music screenshot and tab switching on the release build were verified, then the preview was closed.

### P0-04: shared native UI

- The centered footer and the Agents header are used by Demo, Claude, and the empty preview. The debug and paging controls stay outside the pill. A notice does not switch away from the Music tab.
- The release build, format, Clippy, startup test, Demo navigation, Claude paging with four synthetic sessions, and the empty preview passed through RTK. The preview was closed. B01 and the building of later-stage tabs were not run.

### P0-04: frame 02 passive notice

- The compact notice notch mirrors frame 02: a static ring, a title that matches the type, the alias and tool, and the action on the right. There are no decision buttons or host origin labels that have not been proven.
- Screenshots of Bash, AskUserQuestion, and the demo at 96 DPI were checked. Format, app Clippy, the passive click startup test, and the release build passed through RTK. The preview was closed without running Claude or B01.
- Release test with two requests: clicking the action opens Agents without resolving the permission. The first `SessionEnd` leaves the banner; the second removes the banner and shows the empty panel.

### P0-04: frame 03 Agents panel

- The Demo panel uses a stacked front card and two compact sessions. The drawing layout and hit test use the same geometry. A notice keeps the pin and moves the list below the banner.
- Format, app Clippy, startup test, release build, and synthetic clicks and scrolling passed through RTK. The 96 DPI release screenshot was checked. The preview was closed; real hosts and B01 were not run.
