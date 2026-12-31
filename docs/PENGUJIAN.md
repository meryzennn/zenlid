# Test plan and acceptance criteria

[Home](../README.md) · [Enter results](temuan.md) · [Roadmap](ROADMAP.md)

Prefer deterministic tests in core. Use an injected clock, synthetic payloads, fake processes and test directories. Test hosts and the GPU separately from CI.

## Test matrix

| ID | Scenario | Pass criteria |
| --- | --- | --- |
| D01 | Full, partial, null, empty or broken report, or a new type | No crash, other meters stay correct, no false 0% |
| D02 | Late response, status line with weekly only, ages of 15 minutes and 6 hours | Each window uses the latest observation and the correct age limit |
| D03 | 69 → 70 → 70 → 93 → reset | One notice per threshold, one recovery after confirmation |
| D04 | Truncated JSONL, the same line appears again, file trimmed, unknown model | Latest count per ID, without double counting or made-up prices |
| D05 | Midnight, time zone change, reset, boundary numbers | 999, 1k, 999M and 1.0B for 999, 1,000, 999,499,999 and 999,500,000 respectively |
| H01 | Every PRD 5.2 event, including unknown events and subagents | Session, duration and priority match the table. Idle after 30 minutes without a work event |
| H02 | Two sessions waiting and a late notification | Oldest in the queue first, no duplicate notice for the same request |
| H03 | Pipe missing, busy, unknown message version, probe | The passive helper exits 0, without output, target < 50 ms and binary < 500 KB |
| H04 | Terminal and local Desktop separately, then at the same time | Session identities do not mix. From receiving PermissionRequest to the notice frame < 1 second in every visible sample |
| H05 | v0.5, two requests, fast clicks, changed content and timeout | No automatic permission or permission for a different item. No late decisions |
| H06 | Host responds, app is dead, connection drops or screen is hidden | Controls are inactive, host policy applies and the session does not hang |
| C01 | Connect twice, then Disconnect in the test profile | Single entry, key order and other hooks are preserved |
| C02 | Broken JSON, write permission failure, concurrent changes | No overwriting or loss of other parties' settings |
| C03 | Old status line, Unicode, spaces and different CLI versions | Old output is preserved or the connection is canceled without changes |
| U01 | Hover 199/200 ms and leave 399/400 ms with a simulated clock | Transition only after the deadline. A click opens the destination immediately |
| U02 | Transparent corners at four points, middle of the notch and transitions | Clicks outside reach the app below. Clicks on content do not steal editor focus |
| U03 | Target changes at 120 ms; simulated 30/50/55/60/72/75 fps | Position and velocity are continuous. Position difference across rates < 0.1 DIP at identical times |
| U04 | Notice arrives while the panel is open, pointer returns and drag | Stays on the original page, does not close while dragging |
| U05 | Animations off, long titles, large text and high contrast | Shape switches immediately, important text is readable, status does not depend on color |
| W01 | Two monitors 100/165 Hz, DPI 100/125/150%, negative positions | Anchor is stable and input is aligned with the drawing |
| W02 | Full screen on the same and a different monitor, monitor unplugged | Only the relevant monitor triggers hiding. Returns to a valid monitor |
| W03 | Sleep, resume, Explorer restart and device loss | Recovers without duplicating the instance or replaying old notifications |
| M01 | Spotify, browser, app without metadata, source closed | Song changes < 1 second, fallback within 2 seconds after the source disappears |
| M02 | Pause, seek, rate change, ambiguous volume | Timeline stays correct, unsupported buttons are disabled and the master volume does not change |
| M03 | Multi-timestamp LRC, offset, empty lines and 10 permitted test songs | Synchronization within 200 ms on measured samples. No lyrics data in the report |
| F01 | Four-session focus, pause, double reset and sleep | Phase is correct and does not start a phase automatically after sleep |
| F02 | Explorer, browser, Discord and VS Code, drag in both directions | Copy and move match the action. Remove does not delete the original file |
| F03 | Stable load, GPU without counters and closed panel | Target difference ≤ 5 percentage points from Task Manager. No sampling while closed |
| F04 | Weather offline, location permission denied and feature turned off | Cache age is clear, city selection is available, no connections after it is turned off |
| F05 | Excluded clipboard, Clear and the 21st item | Exclusions are respected, stored data is protected, maximum 20 |
| F06 | Five cities, same date and zone as the official Kemenag schedule | Record every time and its difference, maximum 2 minutes |
| F07 | Tasks, HUD, notifications denied, unknown device status | Tasks persist, HUD 1.5 seconds, no claim that a sensor is safe if data is missing |
| R01 | Per-user install, update and rollback | Settings are preserved, no admin needed and the old build can be restored |
| R02 | Uninstall after the user added their own hook | Only the Zenlid integration is removed, original Shelf files remain |
| R03 | Two PCs, 24 hours and package inspection | No uncontrolled resource growth, personal files or recovery failures |

## Performance measurement

Test the x64 release without a debugger. Record the build, GPU and driver, active refresh rate, resolution, DPI, power mode and other processes. B01–B03 measure the main process. [O01–O06](PERFORMA.md) measure the total addition in the optimization scenarios. Fill in the [evidence sheet](benchmark.csv).

| ID | State | Private working set after one hour | Five-minute average CPU |
| --- | --- | --- | --- |
| B01 | Closed, without audio and animation | < 30 MB | < 0.5% |
| B02 | Claude working, 30 fps ring | < 35 MB | < 1% |
| B03 | Panel open | < 60 MB | < 3% |

1. Measure the private working set of the Zenlid PID with the `Process / Working Set - Private` counter in Performance Monitor. Match the PID through ID Process. Save the byte value and state the conversion used. Proposal: 1 MB = 1,000,000 bytes. Do not replace the metric with private bytes.
2. Sample every second, report the value at minute 60, and the median and maximum of the last five minutes. Total machine CPU = 100 × difference in process CPU seconds / (wall-clock seconds × number of logical processors). If the tool already normalizes, do not divide twice. Measure the CLI and Settings processes separately.
3. On a 165 Hz monitor, the transition target is 55 fps (about 18.18 ms per frame). Repeat opening and closing 30 times. Record the median, p95 and p99 present interval **during transitions**, the number of stalls above two target intervals and visual observations. Separate idle gaps and ring frames. The proposed review limit is p95 ≤ 1.5 target intervals, without repeated stutter. The owner judges the actual smoothness.
4. After the animation finishes, verify that there are no continuous presents. Clock minute changes and data changes may still draw. Check that the `zenlid.exe` release size is < 5 MB. Repeat the measurement after 24 hours ahead of the release.

For H04, use a monotonic clock that can be compared between processes on the same machine. Record the helper receive time, the UI receive time and the first present. Report host delays separately. Simulator results do not replace host testing.

## Additional matrix 1.5

| ID | Stimulus | Pass evidence |
| --- | --- | --- |
| X01 | 0, 1, 2, 3 and 10 sessions | Zero or one without rotation. Three surfaces maximum when idle and a fair queue |
| X02 | Stop or permission at 70, 140, 220 and 310 ms | Correct session, no wrong label, permission takes priority immediately |
| X03 | Pin, hover, click during a transition, full screen and reduced motion | Does not open the replacement session. No delayed rotation is replayed |
| X04 | Different profiles, similar IDs, subagents and replay | Parent cards are separate according to context, without confirmed duplication |
| X05 | Codex CLI and Desktop together, hook not yet reviewed and then reviewed | Does not change trust automatically, does not add context or decisions, an unproven origin stays Unknown |
| X06 | 15-minute Codex bucket, empty secondary, two meter representations | 15m label and one value. No false weekly meter |
| X07 | Antigravity Stop with fullyIdle false, then true, cancellation and error | Background does not trigger Done. Each end reason is distinguished |
| X08 | Percent remaining, amount remaining, login without quota and unknown source | Does not mix amounts and percentages. Agent status is still shown |
| X09 | Song A → B → C, late cover B, empty cover and two songs from one album | C does not use a stale cover. No web image search |
| X10 | Lyrics off, Spotify, browser and source without an artist | No outgoing requests when lyrics are off or song data is incomplete (K35) |
| X11 | Pause, offset ±0.5 seconds, seek, rate 1.5× and 20 card rotations | Lines follow the timeline and the cover stays stable. Measure the error against your own reference |
| X12 | Three providers, active media and a 165 Hz monitor | Record CPU, RAM, handles and present intervals for Zenlid and additional processes. Compare with B01–B03, include the total |

## Scenarios 1.6

Use the [synthetic sequences](../fixtures/scenarios.json) as conceptual input for the reducer. Time is counted from the start of each case. Separate data test results from visual observations on the device. Repeat the [local Desktop](WACOS-CLAUDE.md) procedure for the targeted host version.
