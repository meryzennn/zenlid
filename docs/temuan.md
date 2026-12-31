# Zenlid test findings

[Phase 0 procedure](FASE-0.md) · [Test matrix](PENGUJIAN.md)

**27 December 2026 · P0-01 passed on local Windows and GitHub Actions.** A — mark means there is no measurement yet. Technical references do not count as evidence of execution.

## Phase 0 summary

| Task | Evidence required | Status | Result reference |
| --- | --- | --- | --- |
| P0-01 | Workspace, format, Clippy, tests, release and Windows CI | Passed | [P0-01 results](#p0-01--workspace-and-windows-ci) |
| P0-02 | Meters, match with the host, cost, time and memory of the CLI | CLI meters proven; host comparison pending | [P0-02 results](#p0-02--initial-check-of-the-limit-source) |
| P0-03 | CLI and Desktop hooks, session source, privacy and JSONL samples | Real CLI hooks proven in `-p` mode and with interactive permission dialogs that were approved and denied; JSONL structure and subagent permissions proven in `-p` mode; Desktop not tested yet | [Real CLI results](#p0-03--real-cli-hooks) |
| P0-04 | Three states, click-through, focus and DPI | 100, 125 and 150% scale and the primary monitor lock proven with synthetic input; physical clicks, monitor swapping and unplugging pending | [Scale results](#p0-04--125-and-150-scale) |
| P0-05 | Springs, target changes, adaptive pacing and idle state | Pacing and springs passed automated tests; transition geometry passed the release smoke test. Actual present intervals and the owner's assessment of the adaptive build are pending | [P0-05 results](#p0-05--notch-shape-animation) · [Adaptive pacing](#automated-gates-and-adaptive-pacing) |
| P0-06 | Private working set, CPU and binary size | Two valid B01 runs on the old binary. Two other attempts stopped because of a classifier label, which is not evidence of actual full screen | [P0-06 measurements](#p0-06--prototype-idle-baseline) |

## P0-01 · Workspace and Windows CI

**Run P0-01-local, 27 December 2026 (UTC+7).** Windows 11 23H2 x64, build 22631.4169. Rust and Cargo 1.101.0 (`stable-x86_64-pc-windows-msvc`), MSVC toolset 14.51.36231, Windows SDK 10.0.28000.0, Git 2.45.2.windows.1. The source folder had no Git metadata yet, so this run has no commit ID. Rust was installed in the temporary directory `%TEMP%\zenlid-p0-01-rust`, with `CARGO_HOME`, `RUSTUP_HOME` and `PATH` set per process.

| Check | Result |
| --- | --- |
| `cargo generate-lockfile --offline` | Passed. The lockfile contains three local crates |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed without warnings |
| `cargo test --workspace` | Passed. Two startup tests run both executables and check for a successful exit and empty stdout/stderr |
| `cargo build --workspace --release --target x86_64-pc-windows-msvc` | Passed. Both release executables were also run with stdin closed and exited with code 0 and no output |
| `cargo check --locked -p zenlid-core --target x86_64-unknown-linux-gnu` | Passed from Windows. This is a compile check, without running tests on Linux |
| GitHub Actions workflow | Passed on `windows-latest` for commit `f288c71`. Format, Clippy, tests, MSVC build and executable verification completed. [Windows CI run](https://github.com/meryzennn/zenlid/actions/runs/52060822580) |

| File in `target/x86_64-pc-windows-msvc/release/` | Format and subsystem | Size |
| --- | --- | ---: |
| `zenlid.exe` | PE x64, Windows GUI | 105,984 bytes |
| `zenlid-hook.exe` | PE x64, Windows Console | 105,472 bytes |

The virtual workspace uses the Rust 2024 edition and the release profile from PRD section 12. Core is a portable library that forbids `unsafe`. Clippy requires documentation for `unsafe` blocks across the whole workspace. Both entry points finish immediately. The workspace dependency table is ready to hold shared dependencies when they are needed. P0-01 uses only the standard library. The workflow uses a checkout pinned to a SHA and `contents: read` access to run the checks on push or pull request.

**Context for the current status.** P0-01 and Windows CI passed. P0-02 has evidence from a single CLI meter reading and a UI simulation; the Desktop comparison is still pending. P0-03 has evidence from real CLI hooks and synthetic helper tests; Desktop has not been tested yet. P0-04 is still waiting for physical clicks and monitor swapping. P0-05 is still waiting for 60/100 Hz and the owner's visual assessment. P0-06 has two valid B01 runs on the old binary; the next two attempts stopped because of a classifier label, which is not evidence of actual full screen. All three runs need to be repeated on the new binary. Phase 0 is not finished. Development of A1–A7 proceeds according to [K21](KEPUTUSAN.md); [manual evidence](#checklist-waiting-for-the-owner) is still required.

## P0-02 · Initial check of the limit source

**28 December 2026 · Display simulation without complete meters.** On the Windows x64 release at 96 DPI, the `Test limits` button in the Agents demo shows six different states: both meters available, only 5-hour (0%), only weekly, last data while offline (20 minutes), timeout and CLI not installed. Captures of the panel and the closed card distinguish `0%` from `--`. When offline, the closed card dims the last number. After one cycle, the first view returns. The pin and the permission queue persist; a click at the button's position while the Music tab is open does not change the meters. The process exited with 0.

RTK: format, Clippy, seven `zenlid-app` tests and the MSVC release build passed. All values and data ages above are synthetic. This is evidence for the P0-02 display, not evidence of reading or storing account quota, testing real CLI failures or complete D01 validation.

**27 December 2026 (UTC+7), Windows 11 x64.** Claude Code 2.1.341 is available as a native executable in the npm package. `--version` and `--help` succeeded from an empty probe directory with a new `CLAUDE_CONFIG_DIR`. The help lists `--print`, `--output-format`, `--verbose`, `--safe-mode` and `--no-session-persistence`. This is evidence of flag support in the local build. The SDK documentation says the structured form of `usage_report` is still experimental. [CLI reference](https://code.claude.com/docs/en/cli-reference) · [SDK reference](https://code.claude.com/docs/en/agent-sdk/typescript)

**Non-interactive probe results.** Two attempts were triggered after the owner's interactive step. The first attempt produced no evidence because the PowerShell wrapper did not print a summary. The owner approved a replacement attempt after the wrapper fix was tested with synthetic data.

| Check | Replacement probe result |
| --- | --- |
| Login and directory | The CLI reported a Claude subscription login in the matching test directory |
| Process exit and duration | Exit 0, 1,957 ms |
| Structured report | `usage_report` was read, with no invalid JSON lines |
| Meters with a percentage and reset time | `session`, `weekly_all`, and `weekly_scoped` |
| Peak observed working set | 136,552,448 bytes for the Claude Code process during the probe, sampled as often as every 50 ms |
| Signs of model activity or cost | Did not appear in the fields checked. The actual cost and changes to the account counters have not been verified |

Quota numbers, reset times, and the raw payload were not recorded. This result proves meter reading on one CLI build and one test profile. Whether the percentages and resets match the interactive CLI and Claude Desktop is still unverified.

**Prerequisites for the Desktop comparison.** Claude Desktop was detected as Windows package version 20.3155.1.0 and is running. The test profile for the Desktop process has not been verified. Setting `CLAUDE_CONFIG_DIR` in the test terminal only proves CLI isolation. Windows Sandbox was not found at the standard executable location. The Desktop comparison is pending until a test Windows profile or verifiable Desktop isolation is available. [Claude Code on Desktop guide](https://code.claude.com/docs/en/desktop)

**Local measurement tool.** [`tools/Test-UsageReport.ps1`](../tools/Test-UsageReport.ps1) verifies the test profile's login before it runs one probe, limits the wait to 30 seconds, and summarizes the known meters, the time, the peak working set it managed to observe, and signs of model activity. CLI output is processed in memory. Use the meter numbers only for local comparison. Three synthetic checks with `-SelfTest` passed. A test with a profile that was not logged in also stopped the script before the probe, as intended.

**28 December 2026 · Synthetic probe summary.** `Test-UsageReport.ps1 -SelfTest` passed nine scenarios on Windows PowerShell 5.1 through RTK, without starting Claude. A missing report, broken JSON, a null, empty or malformed list, an unknown kind and invalid numbers did not produce false meters. The partial scenario keeps the weekly 100% even though the reset has no zone and another entry fails. The complete scenario keeps 0% and 38.5%. Unfamiliar kind names and broken entries are counted separately. The account probe has not been tested with this version of the tool.

**Context for continuing.** Compare the windows, percentages and reset times in the interactive CLI and local Claude Desktop with the same test account and observation times close together. If another probe is needed, run `tools/Test-UsageReport.ps1 -RunId <test profile ID> -BaselineChecked` only after the owner approves the repeat according to [P0-02](FASE-0.md#p0-02--test-the-limit-source-once). The cost comparison and repeated measurements are still pending.

## P0-03 · Synthetic event transport

`zenlid-hook.exe --demo-notice` and `--demo-clear` send UTF-8 JSON with LF for one demo session. The helper stays silent with exit 0 if the pipe is missing or busy, or if sending fails. `ZENLID_PROBE` prevents sending. The demo pipe uses a name based on the user SID and the Windows session number, an explicit DACL for the user SID, rejection of remote clients, and overlapped I/O. One local thread waits for I/O, and the app receives a signal when a new status is available. The latest event replaces the old status for the single synthetic session. The payload and SID are not written to the log.

| Windows release check | Result |
| --- | --- |
| Format, Clippy, tests and MSVC x64 release build | Passed. Twelve tests cover JSON validation, recovery from a stuck client, the latest status after a burst of events, and shutdown while a connection is pending |
| Cross-executable test on the desktop | The notice appears and disappears, duplicates do not change the state, probe events and broken JSON are ignored. The app exits cleanly while a client is still connected |
| One timing observation | 46 ms from launching the helper until the first geometry change was observed. This includes helper startup and window sampling. The helper exits without output in 66 ms when the pipe does not exist and 29 ms when it is busy |
| File size | `zenlid.exe` 239,104 bytes. `zenlid-hook.exe` 123,904 bytes |

**Demo path.** The two commands above remain limited to one demo session. The [demo controls](DEVELOPMENT.md#send-a-synthetic-event) do not enable the Claude receiver.

### P0-03 · Passive preview of two sessions

**27 December 2026, Windows x64.** `zenlid.exe --claude-preview` and `zenlid-hook.exe event` use a separate pipe per user, Windows session and test profile ID. The [instructions for trying it](DEVELOPMENT.md#try-the-passive-claude-preview) use a [synthetic fixture](../fixtures/claude-hooks.jsonl). A check of the `CLAUDE_CONFIG_DIR` pattern separates the channels; this is not evidence that the Desktop host uses that profile. No hooks are installed and no account is accessed.

- Format, Clippy with `-D warnings`, `cargo test --locked --workspace` (20 tests) and the MSVC x64 release build passed through RTK. `zenlid.exe` is 299,008 bytes and `zenlid-hook.exe` is 248,320 bytes.
- In the cross-executable test, two waiting sessions appeared as `Claude #1` and `Claude #2`. The panel showed `1 of 2 · Review in Claude` without decision controls. After the first session's `PostToolUse`, the notice shape stayed visible until the second session's `StopFailure`. The preview returned to the closed shape and exited with code 0 when closed.
- The helper exits with 0 and no stdout/stderr when there is no receiver, the profile differs, the probe is active, the JSON is broken, the input exceeds 256 KiB or the sender does not close stdin. Child events produce no notice. Core tests check field selection, attention order and duplicate notifications.
- The results are limited to synthetic events in order of receipt. The origin stays `unknown`. Correlation of late events, multiple requests in one session, H03/H04 latency, CLI/Desktop compatibility and the real transcript format are not yet proven.

**Session duration, 28 December 2026.** On the Windows x64 release build at 96 DPI, the first synthetic session showed `Working · 0m 01s` after `PostToolUse`. After `Stop`, the label `Done · 0m 01s` did not change across two captures 1.06 seconds apart. The Agents panel showed the second session at work and the first session's final duration. The preview closed with code 0.

A simulated monotonic clock checks the 30-minute limit since the last tool activity, the removal of the result from the closed notch after 10 minutes without deleting the panel row, the permission wait time, a new prompt and the schedule of two sessions. This is not a 30-minute measurement or a real host test. Through RTK: format and Clippy passed, and 7 Claude tests in core, 3 hook library tests, 5 app tests and the MSVC release build passed.

**P0-03 / H02 · Cross-session queue, 28 December 2026.** The Windows x64 release build at 96 DPI received 10 synthetic sessions through an isolated test profile. The first session's `Notification.permission_prompt`, the second session's question, then the first session's `PermissionRequest` and repeated notification produced one row for each session. The first label became `Bash permission` without changing its place in the order. Tool names outside the recognized list are not forwarded. Commands and arguments are still discarded.

Synthetic clicks on **Next** and **Prev** and synthetic mouse wheel messages reached the last page without changing the top request. After the first `SessionEnd`, the page adjusted to rows 7–9 and the second question became the priority. The next `StopFailure` did not move away from the Music tab. Clicking the notification reopened the first page of Agents. The test process exited with 0.

RTK: format, Clippy, 9 Claude tests, 3 hook library tests, 1 startup test, 5 app tests and the MSVC release build passed. H02 coverage is limited to overlapping notifications while a session is still waiting. It does not yet distinguish several simultaneous requests in one session or confirm the origin of a notification after a session finishes. This is not a real host test.

**P0-03 / H02 · Late events after closing, 28 December 2026.** In the Windows x64 release preview at 96 DPI with a synthetic profile, `Stop` keeps showing the final result after trailing notifications and tool activity. After `SessionEnd`, resending notifications, permission requests and tool activity does not bring back the old row. Another session's question stays in front. A new prompt with the same ID opens a session with a new alias and zero duration. The test process exited with 0. An initial 100 ms sample did not show the change yet; a check with an initial delay of 360 ms passed. This is not a hook latency measurement.

Core tests also cover `SessionEnd` before a session is seen, old messages that arrive after a new prompt, duplicate notifications while a tool result is in transit and a history capacity separate from active sessions. RTK: format, Clippy, 12 Claude tests, 3 hook library tests, 1 startup test, 5 app tests and the MSVC release build passed. Limits of the evidence: the history of 64 ended IDs exists only in process memory. The helper time is not evidence of the host's turn identity.

**P0-03 / H04 · Helper event counter.** The helper sends the `QueryPerformanceCounter` value ahead of the event to the pipe. `at` is a raw QPC counter, not Unix milliseconds; the examples in the data contract and the PRD use synthetic counter fixtures. Reducer fields use unit-neutral names (`helper_at`, `ended_at`); QPC orders events across processes, while the UI's `Instant` measures durations. All repo checks through RTK passed: format, workspace Clippy, workspace tests (11 app, 1 app startup, 26 core, 5 hook, 1 hook startup), the MSVC release build, the release app smoke test, and `cargo doc --locked --workspace --no-deps`. The evidence is still synthetic; it does not yet measure real Claude hook events or present latency.

**P0-03 / H03 · Stuck helper and busy pipe, 28 December 2026.** The helper now reads stdin before it opens the pipe, so a process still waiting for input no longer holds the only connection. The 25 ms limit applies from the start of sending until the write completes. On the Windows x64 release build at 96 DPI with a synthetic profile, 8 of 8 `PermissionRequest` events appeared while two other helpers were stuck.

Process time was measured from the outside, with 20 samples per condition. All exited with 0 and no stdout/stderr.

| Condition | Median (ms) | Maximum (ms) | Above 50 ms |
| --- | --- | --- | --- |
| Pipe does not exist | 12.9 | 78.6 | 1 |
| Sent | 11.8 | 14.2 | 0 |
| Probe active | 11.9 | 14.0 | 0 |
| stdin not closed | 46.1 | 48.0 | 0 |
| Pipe held by another client | 21.1 | 36.0 | 0 |

The only sample above the target is the first launch after a build; the cause has not been confirmed. The < 50 ms target is therefore not yet proven for a cold launch. The time from launching the helper until the notch width first changed was recorded as 27–32 ms. This is not a frame with a readable notice and not H04 on a real host. `zenlid-hook.exe` is 250,880 bytes. If the pipe stays busy until the time limit, the event is dropped without being resent.

RTK: format, workspace Clippy, 5 hook tests, 5 app tests and the MSVC release build passed.

### P0-03 · Real CLI hooks

**28 December 2026, Windows x64, Claude Code 2.1.358.** With the owner's approval, 10 hook events were installed only in the `settings.json` of the P0-02 test profile. Existing entries were kept and an initial copy was saved in the same profile. The main Claude configuration and credentials were not opened. Four short prompts were run with the Haiku model from the demo folder through `claude -p`. Recording was limited to event names, relative times, exit codes and whether there was output.

| Run | Events reported by the host | Notch display |
| --- | --- | --- |
| Write allowed for that run | `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` | `Working` with a duration |
| Write without permission | `UserPromptSubmit`, `PreToolUse`, `PermissionRequest`, `Stop` | `Needs you`, `Write permission · Review in Claude` |
| Two simultaneous sessions, one allowed and one not | Both rows above combined | Two separate rows. The first session changed from `Working` to `Done` while the second session kept waiting |

- All 16 reported hooks exited with 0 and no output. In the first two runs, the gap from `hook_started` to `hook_response` in the CLI stream was 25–45 ms for eight hooks.
- `SessionEnd` does not appear in the CLI stream. Both rows disappeared from the panel after the CLI process finished, consistent with how that event is handled.
- The host denied Write without permission. The requested file was not created, so the hook did not change the permission decision.
- After an automatic denial there is no completion event. The notice stayed until `Stop`, about 2–3 seconds in two runs.

Not tested yet: Esc while Claude is writing an answer, `Notification`, `StopFailure`, Claude Desktop and the H04 time limit.

**Interactive session, `auto` permission mode.** The owner ran two turns in the terminal. The notch status recorder logged `Working` then `Done` in both turns, and the idle shape after `/exit`. Write was approved automatically by the session's permission mode (`source: config`, `reasonType: mode`), so the host did not ask for permission and, as expected, no notice appeared. The permission dialog requires a session with `--permission-mode manual`.

**Interactive session, `manual` permission mode.** The mode was set with a flag for that session only. The owner requested one Write and approved it in the terminal. The transcript recorded a one-time approval by the user (`user_temporary`, `once`).

| Time since the window opened | Recorded notch status |
| --- | --- |
| 86.9 seconds | `Working` |
| 88.8 seconds | Permission notice |
| 91.9 seconds | `Working` |
| 93.0 seconds | `Done` |
| 104.4 seconds | Idle after `/exit` |

The requested file was detected at 91.4 seconds, after the approval. The notice appeared once and disappeared without any action in Zenlid. The recorder samples about every 0.2 seconds and waits for two identical samples, so these numbers are not an H04 latency measurement. The dialog was answered in about three seconds, so the `Notification.permission_prompt` that follows has not been observed yet.

**Permission denied in the terminal.** In another `manual` session, the owner denied one Write. Claude Code sent `Interrupt` at 87.7 seconds, without `PostToolUse` or `Stop`. The recorder logged the notice at 86.5 seconds and the idle shape at 88.1 seconds. The requested file was not created, and the next prompt showed `Working` again.

The attempts to press Esc while Claude was writing have not proven anything yet. Both stories finished with `Stop`, and the transcript has no interruption marker in those turns. `Notification.permission_prompt` was not sent either, because the dialog was answered in 1.4 seconds.

### P0-03 · Subagents and late events

**28 December 2026, Claude Code 2.1.358.** Four short Haiku prompts were run in the test profile. An additional test hook recorded event names, whether `agent_id` was present, the agent type and known tool names. Prompt contents and arguments were not recorded.

- `PreToolUse`, `PostToolUse`, `PermissionRequest`, `SubagentStart` and `SubagentStop` from a subagent carry `agent_id`. The parent's `Agent` tool events do not carry it.
- The previous version discarded all child events, so a permission requested by a subagent did not raise a notice. Long child activity also did not hold off the parent's 30-minute limit.
- A subagent's permission now appears on the parent card until the same subagent continues with a tool or stops. A real run with Write without permission recorded `Working`, the notice, `Working`, then `Done`. A run with Write allowed recorded `Working` then `Done`, without a premature `Done` when the subagent finished.
- In both runs, the child transcript was in `<session>/subagents/agent-<id>.jsonl` along with a `.meta.json` file.

In one run, `UserPromptSubmit` did not change the notch. Synthetic measurements showed that the old helper always lost events whose data arrived after the 25 ms limit. The link to that run is a guess. The limit is now 250 ms and is only used when data is late or the pipe is busy.

| Condition | Lost before | Lost after | Helper median after |
| --- | --- | --- | --- |
| Normal | 0 of 25 | 0 of 20 | 14 ms |
| 24 other processes started at the same time | 0 of 25 | 0 of 20 | 33 ms |
| Data 40 ms late | 25 of 25 | 0 of 20 | 48 ms |
| Data 150 ms late | Not measured | 0 of 20 | 157 ms |

Without Zenlid running, the helper exits with a median of 13 ms and a maximum of 46 ms over 20 samples. If the host never closes stdin, the helper exits after 265–279 ms. That case and late data exceed the 50 ms H03 target, a choice made so that permissions are not lost. `zenlid-hook.exe` is 250,368 bytes.

### P0-03 · Session JSONL structure

**28 December 2026, Claude Code 2.1.358.** Four transcripts from the `-p` runs above were examined in memory. Only field names, types and counts were recorded. Conversation contents were not displayed or copied. The [transcript fixture](../fixtures/claude-transcript.jsonl) was rewritten with synthetic values.

| PRD 5.3 rule | Result in four files |
| --- | --- |
| Location `projects/<project>/<session>.jsonl` | Matches. The file name equals `sessionId` |
| `message.id`, `message.model`, `message.usage`, `timestamp` on `assistant` lines | Present in 12 of 12 lines |
| One message appears on several lines | Happens once in every file. 12 lines represent 8 messages. The `usage` values on repeated lines are the same |
| `cache_creation` breakdown | Contains `ephemeral_5m_input_tokens` and `ephemeral_1h_input_tokens`. Their sum equals `cache_creation_input_tokens` in 12 of 12 lines |

- Summing every line would double count. Summing `cache_creation_input_tokens` together with its breakdown also double counts.
- Only 12 of 186 lines are of type `assistant`. There are 15 line types, including internal ones such as `api-request-blob`. The parser needs to skip unknown types without storing their contents.
- The transcript records `entrypoint` as `sdk-cli` for `-p` mode. This value is outside the `cli`, `desktop` and `unknown` list in the data contract. Interactive terminal sessions are recorded as `cli`. The value for Desktop and the environment variables visible to hooks are not known yet.
- Not observed yet: `usage` that changes on the same message, the `<synthetic>` model, the `subagents` folder, truncated lines and files that shrink.

## P0-04 · Native notch prototype

The prototype uses synthetic media and session data. Win32 runs a message loop that waits for messages and uses one-shot timers for the 200 ms hover and the 400 ms exit. Direct2D draws to the HWND and DirectWrite renders the text. The window region follows the physical size so that hit tests pass through the bottom corners. Sizes are separated into `zenlid-core`; the `windows` crate is only used on the Windows target for the app. DirectComposition draws the ring; evidence of motion and smoothness is recorded in P0-05. The real host is still pending.

| Check on Windows 11 x64 | Result |
| --- | --- |
| `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` | Passed without warnings |
| `cargo test --workspace` (initial prototype) | Passed. The initial smoke test creates an HWND and draws three shapes. Core tests check simulated geometry at 96, 120 and 144 DPI. Testing of the fourth shape and the empty state is recorded below |
| `cargo build --workspace --release --target x86_64-pc-windows-msvc` | Passed. `zenlid.exe` 132,608 bytes and `zenlid-hook.exe` 105,472 bytes |
| `cargo check --locked -p zenlid-core --target x86_64-unknown-linux-gnu` | Passed as a portable compile check |
| Window visible at 96 DPI | Actual sizes 440 × 32, 480 × 72, and 540 × 304. Synthetic click messages trigger the shape changes. In all three, `WindowFromPoint` hits the notch at the bottom center and hits a test window from another process at both bottom corners |
| Focus | The foreground window stays the same while the prototype is visible and changes shape with synthetic messages. `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE` |

**P0-04 · Agents empty state, 28 December 2026.** The view without sessions follows frame 12: a 540 × 234 DIP panel, a ring and two centered lines of text, and a footer at y=184 DIP. `--empty-preview` opens a static empty panel without a listener or a primary instance; `--idle-preview` stays compact for measuring B01. A native release screenshot at 96 DPI through Orca shows the frame 12 layout; the HWND region measured 540 × 234 px at offset (11, 0). The header reads `Demo offline` because the preview is isolated without a listener. Core tests check the 144 DPI scale; the startup smoke test draws four shapes, including `ExpandedEmpty` with an empty Claude snapshot. Format, app Clippy, the startup test and the release build passed after the preview change. `Measure-NotchIdle.ps1 -Seconds 5` was valid (six samples, zero unexpected shapes); this is not a B01 run.

**How to review.** Run the release executable. Hovering opens the panel. A left click selects a page, a right click turns the synthetic notice on or clears it. The panel provides **Test demo notice** and **Exit preview**. Shape changes are still instant. The [README](../README.md) contains the build commands and controls.

**Context for continuing.** P0-02 and P0-03 still have pending host verification. On the visual path, test physical clicks into other apps, hover and exit timing, and 125% and 150% scale on Windows. The instant switching above is the state at the time of the P0-04 test. Animation is proven separately in P0-05.

### P0-04 · 125% and 150% scale

**28 December 2026, Windows 11 x64, 1920 × 1080 primary monitor.** With the owner's permission, the primary monitor's scale was changed temporarily through the Windows display configuration interface, then returned to 100%. The second monitor was not changed.

The first test found a bug. When the scale changed while Zenlid was running, the notch kept its old size for the eight seconds of observation. Three control windows with the same popup style also did not receive `WM_DPICHANGED`, while a normal window did. All control windows received `WM_DISPLAYCHANGE`. Zenlid now reads the DPI from the monitor on that message and at startup.

| Scale | Closed | Notice | Panel | Title position while opening |
| --- | --- | --- | --- | --- |
| 100% | 440 × 32 | 480 × 72 | 540 × 304 | Fixed in 45 of 45 samples |
| 125% | 550 × 40 | 600 × 90 | 675 × 380 | Fixed in 45 of 45 samples |
| 150% | 660 × 48 | 720 × 108 | 810 × 456 | Fixed in 46 of 46 samples |

- Every shape is centered on the monitor. Points to the left, right, below and at the bottom corners do not hit the notch. Synthetic clicks select the correct row at all three scales.
- After the fix, the new size was detected 0.02–0.04 seconds after the scale changed. A panel that is already open adjusts too.
- Text and the ring are drawn at the target resolution. Panel captures at 125% and 150% show no clipped text.

RTK: format, workspace Clippy, 6 app tests and the MSVC release build passed.

**Primary monitor.** The owner decided that the notch appears only on the primary monitor ([K20](KEPUTUSAN.md#28-december-2026)). On a PC with two monitors, the notch window was forcibly moved to the second monitor. The notch returned to the center of the primary monitor after a display change message and also when the panel was opened. Not yet tested: physical clicks and hover, swapping the primary monitor in Windows settings, unplugging a monitor, and different scaling on the two monitors.

**P0-04 / W01 · Release position on two active monitors.** Without changing the pointer or focus, the release `--idle-preview` was created while Windows reported `DISPLAY1` as primary (1920 × 1080) and `DISPLAY2` as the second monitor at (−1080, −348). `Screen.FromHandle` placed the HWND on `DISPLAY1`, with bounds at 679,0 and a size of 562 × 326; the foreground did not change. The test preview was closed. This is evidence of the window position in the current monitor arrangement, not a test of unplugging or swapping monitors.

**P0-04 · Permission notice navigation, 28 December 2026.** On the Windows x64 release at 96 DPI, a demo notice appeared without switching away from the Music tab. Clicking the banner opened Agents, highlighted the waiting session, and did not change the queue. Captures of the banner before and after the click were identical. The native smoke test confirmed that adding a session at the back does not cancel the click, while a change of the top session cancels it on the demo and Claude banners and on the closed Claude notch. A new click successfully opened Agents. No account was called and no permission decision was made from Zenlid. RTK: format, Clippy, seven app tests, the release build and the smoke test passed; the preview exited with 0.

**P0-04 · Scrolling while the list shrinks, 28 December 2026.** In the release preview at 96 DPI with four synthetic Claude sessions, two half steps after a 320 ms delay did not combine with the old input. Scrolling back from the page boundary returned to the previous page immediately. When `SessionEnd` left three sessions within the same gesture, the panel stayed on Agents; a new scroll after the delay could open Music. The first two attempts did not meet the ownership check for the capture area; in the complete attempt all sample points belonged to the preview. The preview was closed. The test used synthetic `WM_MOUSEWHEEL`, not a physical wheel or touchpad.

RTK: format, Clippy, 10 app tests, the MSVC release build and the smoke test passed. The simulated clock test checks the 249/250 ms delay boundary, moving between scroll areas, and reversing direction at both ends of the list.

**P0-04 · Panel header, 28 December 2026.** On the Windows x64 release at 96 DPI, clicking the demo audio icon opened Music with the permission notice still visible. Clicking the banner returned to Agents. Captures of the title, Unpin button and banner were identical before and after navigation when the priority was the same. An initial comparison that captured the button before the request arrived also compared the row background color, which changed when the priority moved.

In the synthetic Claude profile, the number next to Agents changed from 0 to 4, stayed at 4 while the second page contained only one row, then dropped to 3 after `SessionEnd`. The audio icon area did not show a button or change the tab in that profile. The smoke test also canceled a click that started on the icon and was released on the Music tab. RTK: format, Clippy, 10 app tests, the MSVC release build and the smoke test passed. Both previews were closed. No PC audio was played or read.

**P0-04 / U05 · High contrast, 28 December 2026.** The notch reads `COLOR_WINDOW`/`COLOR_WINDOWTEXT` and `COLOR_HIGHLIGHT`/`COLOR_HIGHLIGHTTEXT` when Windows reports a contrast theme. The renderer releases the old ring texture if the palette changes. The native window test at 96 DPI used a temporary build with a synthetic palette source: color and theme change messages switched the palette light → dark → normal. Pixel samples checked the background, pin and active tab; captures also showed that the permission label and Music panel stayed readable without agent colors. The preview was closed and Windows settings were not changed. Choosing a theme through Settings and large text scaling have not been tested.

RTK: format, Clippy, 11 app tests, the MSVC build and the release smoke test passed. The temporary build only replaced the palette source for testing and is not the release executable.

**P0-04 / U05 · Long titles, 28 December 2026.** A DirectWrite test confirmed that short titles are not truncated and long titles stay on one line at the width of the closed notch (127 DIP) and the Music panel (386 DIP). In a native window at 96 DPI, a temporary test build with a synthetic title showed an ellipsis at both widths. The title did not overlap the clock, agent card, or song details. The preview was closed. RTK: format, Clippy, 12 app tests, the MSVC release build and the smoke test passed. The Windows text scaling setting was not changed.

**P0-04 / W03 · Renderer recovery, 28 December 2026.** The native smoke test injected `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED` and `DXGI_ERROR_DEVICE_RESET`: the old renderer was released, the next draw waited for a retry, and hiding canceled the retry. In a temporary test build with a visible window at 96 DPI, a Windows timer rebuilt the renderer after each synthetic error. Captures of the Music content and banner stayed the same, and the Unpin button stayed the same after returning to Agents. There was no real GPU reset, sleep or Explorer restart; recovery time was not measured. RTK: format, Clippy, 12 app tests, the MSVC release build and the smoke test passed. The test preview was closed.

**P0-04 / W03 · Suspend and resume, 28 December 2026.** The native smoke test injected synthetic power notifications. The notch stayed hidden when it was notified that the display was on before resume, and when the system woke automatically with the display still off. After the display turned on, the Music tab was preserved and only unfinished requests appeared. On the release build at 96 DPI, a notch that was moved while hidden returned to its original position on the primary monitor without taking focus. Notices that had already been cleared did not reappear. An interrupted 5-second run of the measurement tool recorded `system_suspend`, rejected the series, and closed the preview.

RTK: format, offline Clippy, 12 app tests, the MSVC release build and the smoke test passed. There was no physical sleep, power setting change or baseline measurement.

**P0-04 / W03 · Recovery after the taskbar is recreated, 28 December 2026.** On the Windows x64 release at 96 DPI, a test window that was deliberately moved and removed from topmost returned to its original position on the primary monitor after receiving the `TaskbarCreated` message. The HWND stayed the same, the notch did not take focus, and captures of Music and the permission banner did not change. The same message during suspend did not make the notch visible. Launching a second executable after resume reused the main HWND, and the pin was preserved. The preview exited with 0. RTK: format, Clippy, 12 app tests, the MSVC build and the smoke test passed. The message was sent only to the Zenlid HWND; the Explorer process was not restarted.

**P0-04 / U04 · Dragging and a new banner, 28 December 2026.** In the native smoke test, a demo request arrived while the button was pressed on the banner. The pointer left, released over Music and came back. After it returned, the panel stayed Expanded on the Music tab, both requests remained pending, and no old click was restored. A new click on the banner opened Agents. This result follows rule U04; it is not an action that approves or denies a permission.

RTK: format for the whole workspace, Clippy for `zenlid-app`, 12 app tests, the MSVC release build and the smoke test of the release executable passed. There was no policy change, Claude profile change or long measurement.

**P0-04 / U02 · Hit testing the compact shape, 28 December 2026.** On the actual release HWND, six points were checked without changing the pointer position or focus: the center and top edge hit the notch; the two transparent bottom corners passed through the HWND; the middle of the bottom edge hit the notch. The window canvas is 562 × 326 pixels; the compact area is at (61, 0) and measures 440 × 32 pixels. This is `WindowFromPoint` confirmation on the current desktop, not evidence that every background app processes input identically or a physical mouse click test.

## P0-05 · Notch shape animation

**Animation effects disabled, 28 December 2026.** The native smoke test on the Windows release build fed the preference change directly into the app without changing system settings. When card rotation was stopped at 40 ms (old card readable), the old card stayed visible; at 140 ms (blank text) and 200 ms (new card readable), the new card stayed visible. No rotation or card timer was left behind. Turning animation back on started a new reading delay. While the panel was moving, turning the effect off completed the resize immediately; the permission request stayed visible. The smoke test also ran the renderer before and after the change. A broadcast from real Windows settings and the present rate were not measured in this test.

RTK: format, Clippy, seven `zenlid-app` tests, the MSVC release build and the smoke test of the release executable passed.


The damped spring model in `zenlid-core` uses a response of 0.38 seconds and damping of 0.82, following the design tokens. A target change carries over the position and velocity from the old target up to the time of the change. The Windows app schedules frames through a one-shot timer while the spring is active, following the refresh rate reported by the display mode. When the spring settles, the frame timer stops and the UI thread goes back to waiting for messages. An unchanged pixel size does not reapply the window region. When Windows animation effects are off, the shape switches immediately, following the Windows preference.

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed |
| `cargo test --locked --workspace` | Five tests passed, including equal simulated positions at 60/100/165 Hz within 0.1 DIP and continuity when the target changes at 120 ms |
| `cargo build --locked --workspace --release --target x86_64-pc-windows-msvc` | Passed. `zenlid.exe` 143,872 bytes |
| Prototype visible on Windows 11, 96 DPI, 165 Hz display mode | Synthetic input changed Compact to Notice and then to Expanded while moving. 18 and 50 distinct shapes were recorded in two sampling windows, with 68 consistent hit test checks during motion. The top center anchor was stable, the foreground stayed the same, and the final geometry was stable during 250 ms of observation |

The sampling above observes HWND geometry changes. Present intervals, frame percentiles, and idle resource use have not been measured. Windows effects were on in this desktop test. The immediate switch path is covered by the smoke test, while changing the Windows setting from on to off has not been tested directly. Tests at 125% and 150%, two monitors, physical clicks and the owner's smoothness assessment are still pending.

**Context for continuing.** Repeat the visual test following the [P0-04/P0-05 guide](FASE-0.md#p0-04-and-p0-05--shape-and-motion). Use the [P0-06 protocol](PERFORMA.md) for present intervals and the RAM and CPU baseline. The prototype still uses synthetic data.

**One instance per Windows session.** `zenlid-app::instance` keeps one preview per user in the same Windows session. The mutex lives as long as the main process. When the executable is opened again, the second launcher looks for an HWND with a matching user marker, asks the existing panel to open, then exits. In a test of two nearly simultaneous launches on Windows, one window survived and opened the panel while keeping the foreground focus. A unit test also verifies that the mutex is available again after the last handle is closed. Format, Clippy, six tests and the release build passed. This executable is 152,576 bytes. Start the next P0-06 run from scratch if measuring this build.

**Renderer and local clock.** `zenlid-app::render` now uses Direct3D 11 with BGRA support, a two-buffer premultiplied alpha swap chain, Direct2D and DirectWrite, then shows the result through DirectComposition. The buffer holds the panel and the motion margin, so per-frame sizes do not reallocate the buffer. `zenlid-app::clock` reads the Windows local time and updates the clock at minute boundaries. The panel also shows the date. The clock does not add an active draw loop when idle.

On the Windows x64 release, prototype pixels were visible through DirectComposition and the clock text pixels changed when the minute changed. A repeated geometry test at 165 Hz and 96 DPI recorded 67 consistent hit test checks, a stable anchor, and an unchanged foreground when the target shape was changed. Format, Clippy, seven tests and the release build passed. `zenlid.exe` is now 158,208 bytes. GPU/CPU and RAM results from the previous renderer are not used for this build. Tests across DPI values, the graphics fallback and actual present intervals still need to be proven.

**Rotation and attention for several synthetic sessions.** The Codex, Claude, and Antigravity cards appear in turn after a 4-second reading delay, with a 320 ms transition. The Agents panel provides **Request** and **Clear** per session. The oldest notice stays in front, the open tab is kept, and rotation stops while a notice is still pending or the panel is open. The Windows animation preference determines whether automatic rotation is active. The demo IPC path is still limited to Claude sessions, while all demo sessions can be triggered from the panel.

The core tests use the `interrupt-motion` scenario from the fixture and check deduplication, queue order and the text switch boundary. On the release executable, card colors appeared in the right order and the media zone pixels stayed identical during two switches. The desktop test triggered Antigravity from the panel, added Claude through the helper, cleared Antigravity and confirmed that Claude moved forward until the queue was empty. Format, Clippy, 15 tests and the release build passed. `zenlid.exe` is 245,760 bytes. An actual capture of the demo panel is stored locally in `target/zenlid-demo-sessions.png`.

**P0-05 / X03 · Selecting and pinning demo cards.** On the Windows x64 release build, synthetic clicks selected Claude and then pinned Antigravity. Two consecutive requests placed Codex ahead of Claude. After both were cleared, the selection indicator returned to Antigravity. After the panel was closed for one rotation interval and opened again, Antigravity was still pinned. The **Unpin** button released the pin. The pixel check covered only the test window. The process exited with code 0.

Format, Clippy, 18 `zenlid-core` and `zenlid-app` tests and the MSVC release build passed through RTK. The core tests cover moving the pin while there is a request and the rotation order after the pin is released. Physical clicks during a transition and the Windows reduced motion setting were not tested in this run. The pin lasts only while the synthetic preview is running.

**P0-05 / X03 · Mouse wheel and clicks during rotation, 28 December 2026.** Synthetic mouse messages to the Windows x64 release window moved the cards forward and backward, including two half-step inputs and a move from the first card to the last. The pin and pending requests held back the move. The wheel outside the list switched tabs. Pressing **Pin** and then releasing on **Request** triggered neither.

Holding a click from Codex until the automatic switch finished still opened Codex. When neither label was visible, the panel showed **Choose a session** with no selection until a row was clicked. Both test processes exited with code 0. Format, Clippy, 20 `zenlid-core` and `zenlid-app` tests and the MSVC release build passed through RTK. Delivery of the physical wheel to an inactive window depends on Windows settings and has not been tested.

**P0-05 · Activity ring, 28 December 2026.** The ring uses a separate DirectComposition visual with 48 angular positions per 1.6-second turn. The schedule of 30 steps per second needs no additional draw timer on the UI thread. See [DirectComposition animation repeat](https://learn.microsoft.com/en-us/windows/win32/api/dcompanimation/nf-dcompanimation-idcompositionanimation-addrepeat).

On the Windows x64 release at 96 DPI, comparing two captures of the inside of the closed notch showed 174 changed pixels, all in the ring area. Eight samples of the ring area in the header showed eight different images while active, one image while waiting for permission, then eight after the demo permission was cleared. The synthetic Claude preview showed a static area before `UserPromptSubmit`, movement while working and a static area after `Stop`. Two sample areas in `--idle-preview` were also static. All three processes exited with code 0.

Format, Clippy, five `zenlid-app` tests and the MSVC release build passed through RTK. These short visual samples do not measure the actual present rate or the B02 load. Changes to Windows animation effects and other physical DPI values have not been tested for the ring.

**P0-05 · Present intervals at 165 Hz, 28 December 2026.** The measurement used a temporary copy of the same source, plus a recorder for `Present` and `GetFrameStatistics` times. That copy is not in the repo. Synthetic mouse messages opened and closed the panel on Windows 11 x64, 96 DPI, with demo data. One refresh at 165 Hz is 6.06 ms.

The old schedule calculated the next frame from the last wake time, so timer lateness accumulated. The new schedule steps from the planned time and starts at the beginning of the motion. After a delay of more than one interval, the schedule continues from that moment without catching up on frames.

| First 230 ms of motion | p50 (ms) | p95 (ms) | p99 (ms) | Maximum (ms) | Missed refreshes |
| --- | --- | --- | --- | --- | --- |
| Open, old, 30 times | 6.43 | 8.73 | 12.14 | 12.38 | 118 of 742 (15.9%) |
| Open, new, 20 times | 6.10 | 8.07 | 12.09 | 12.46 | 39 of 561 (7.0%) |
| Close, old, 30 times | 6.49 | 7.15 | 8.26 | 9.45 | 58 of 869 (6.7%) |
| Close, new, 20 times | 6.07 | 6.97 | 7.58 | 11.89 | 10 of 601 (1.7%) |

- Two alternating rounds with 10 cycles per version pointed in the same direction for the drift-free schedule. Locking the schedule to the DWM refresh time did not give consistently better results, so it is not used.
- Frames after 230 ms are excluded. In the tail of the spring, the pixel size often does not change and Zenlid deliberately does not draw.
- About two refreshes per motion are still missed when opening. The first interval still has a median of 8.0 ms. The cause has not been determined.
- `--idle-preview` produced zero presents during 8 seconds. The Claude preview while working produced six presents in 6 seconds, matching the per-second duration update. Ring rotation does not add presents from Zenlid.

RTK: format, workspace Clippy, 6 app tests and the MSVC release build passed. Not yet measured: 60 and 100 Hz, two monitors, other DPI values, high system load and a smoothness assessment by the owner.

**P0-05 · Content motion while the panel opens, 28 December 2026.** The owner judged the 165 Hz animation smooth, but the panel content appeared to move diagonally on hover. A screen recording at 96 DPI confirmed this: the title shifted 51 px to the left while the panel came down, because the content was attached to the left edge of the widening window.

The window now has a fixed size. The region and drawing follow the spring, while the content uses the position of the destination shape. An attempt that still moved the window every frame left a jitter of 1–4 px, because the window move and the present are not synchronized.

| Check on the release build | Result |
| --- | --- |
| Title while opening, 4 times | Position fixed in 161 of 165 samples. The other four samples were taken while the first letter was still covered by the edge of the shape |
| Text while closing, 4 times | Position fixed in 197 of 197 samples |
| Click-through | Points on the left, right, bottom and bottom corners do not hit the notch in the closed shape and the panel |
| Synthetic input | Row selection, Pin, wheel, tabs, clicks while moving, notices and Exit preview work |

The region was previously one pixel shorter than the drawing at the bottom edge and has been aligned. `Measure-NotchIdle.ps1` now reads the region size because the window size no longer represents the shape; a 5-second tool check passed. RTK: format, workspace Clippy, 6 app tests and the MSVC release build passed. Present intervals have not been remeasured on this build. The owner approved the motion after the fix. Two monitors are still pending.

**Measurement context.** `Measure-NotchIdle.ps1` opens `--idle-preview`, so the B01 load uses the clock and a display with no sessions and no synthetic audio. A 6.051-second check on this build recorded seven closed samples and verified the pipe owner. This is a tool check, not yet a baseline. Active rotation needs a separate measurement scenario.

**Visibility in full screen and with the display off.** `zenlid-app::visibility` uses foreground events and geometry changes of the foreground thread. The full screen branch checks for a window without a caption that covers the notch's monitor. Ordinary windows with a caption are excluded. The `GUID_SESSION_DISPLAY_STATUS` notification holds the notch back while the display is off. While it is held back, the clock, hover and rotation timers stop, and demo events are still accepted. After it reappears, the notch keeps its tab and pending notices.

The native smoke test hid the test window, injected a notice while it was hidden and then verified that the Notice shape returned without becoming the foreground. Unit tests cover monitor coverage including negative coordinates, and decoding of the display off, on and dimmed states. Format, Clippy, 17 tests, the Windows x64 build and the smoke test of the release executable passed. `zenlid.exe` is 249,856 bytes. Full screen tests that rely on activating an external window are not yet consistent because the foreground moved or the fixture failed to obtain the foreground. A physical display off, two monitors and unplugging a monitor have not been tested. [Windows reference for session display status](https://learn.microsoft.com/en-us/windows/win32/power/power-setting-guids)

**P0-04 / U01 · Hover deadlines, 28 December 2026.** The smoke test on the real HWND uses a simulated clock: at 199/399 ms the shape has not switched yet, at 200/400 ms the target changes. The pointer leaving before opening and re-entering before closing cancels the timer; messages from a canceled timer do not trigger a transition. A layout update that does not change the relative pointer position keeps the deadline. A synthetic click on the left side opens Music without waiting for hover.

On the release build at 96 DPI, a short test with synthetic input and `WM_DISPLAYCHANGE` messages produced the shapes 440 × 32 → 540 × 304 → 440 × 32 without taking focus. Two initial checks used a wait time that was too short to be sure the spring had stopped; one of them read a height of 307 pixels. This result proves the final state, not physical latency or frame time. Display settings were not changed and the preview exited with 0. RTK: format, Clippy, seven app tests, the MSVC build and the smoke test of the release executable passed.

## P0-06 · Prototype idle baseline

The initial run used the x64 release without a debugger on Windows 11 23H2 (22631.4169), a Ryzen 5 5500 with 12 logical processors, an RTX 3050 with driver 32.0.16.1714, about 16 GiB of RAM and the High performance power mode. The prototype showed static synthetic data in the closed shape. This run measured the main component before the hook receiver was available, so it does not yet validate O01.

[`tools/Measure-NotchIdle.ps1`](../tools/Measure-NotchIdle.ps1) takes one sample every second from `Process / Working Set - Private`, checks the process ID, and reads the cumulative CPU time. The script also checks whether the closed shape stays visible in every sample. A seven-second tool test produced eight valid samples. This short test proves that the data collection tool works.

| Run | Partial samples | Result |
| --- | --- | --- |
| `B01-static-01` | 289 samples in 288 seconds | Six samples outside the closed shape. The run was stopped to start an independent run |
| `B01-static-02` | 35 samples in 34 seconds | Two samples outside the closed shape. The preview process was no longer running at the next check |

Both series are stored locally in `%TEMP%/zenlid-p006-b01-static-01/samples.csv` and `%TEMP%/zenlid-p006-b01-static-02/samples.csv`. Neither meets the 60-minute window, so [benchmark.csv](benchmark.csv) has not been filled in. The local build is based on `27c9f12` with P0-04/P0-05 changes that are not yet committed. The SHA-256 of the measured executable is `83fa21b3c6df16da8bff274f1e09bca219592f2afb8e3953f16209df87ebd7b7`.

**Follow-up run.** The owner approved `B01-static-03`. The run samples and summary are stored in `%TEMP%/zenlid-p006-b01-static-03`. The local recorder adds data to `benchmark.csv` only if the series meets the measurement requirements.

**Context for continuing.** Run `tools/Measure-NotchIdle.ps1 -OutputDirectory <new directory>` when the notch can be left closed for one hour. The script starts a new preview, stops the run when the closed shape disappears or the process exits, and writes a partial summary if there are already samples.

**B01-static-03 result.** The series did not meet the measurement conditions. There were 270 samples, 1 sample outside the closed shape, and a maximum gap of 1.05 seconds. The data was not entered as a B01 baseline.
**B01-static-04 result.** The measurement stopped automatically at 459 seconds because one sample left the closed shape. Of 460 samples, the first 459 were closed and the last was not. The series does not meet the B01 baseline requirements. It recorded a maximum gap of 1.087 seconds, a final private working set of 13,930,496 bytes, a median of 13,459,456 bytes and a p95 of 13,737,984 bytes in the last window. CPU in that window was 0.01085% of the machine (12 logical processors). 96 DPI. Build SHA-256 `0e29fbb5145e53eebb9aa4152e1851509dfd3b4e32721dafeb3962b77117b06f`. The partial data was not entered as a baseline. The old measurement tool left the preview process it had opened running after the measurement stopped; the visible panel came from that preview. `tools/Measure-NotchIdle.ps1` now closes its own process on the measurement exit path. A 5-second cleanup smoke check produced 6 closed samples and exit 0; no `zenlid.exe` process remained. This is not a baseline measurement.
**B01-static-05 result.** The measurement stopped automatically at 155.06 seconds after one sample was no longer closed. The series does not meet the B01 baseline requirements. It recorded 156 samples, a maximum gap of 1.075 seconds, a final private working set of 14,835,712 bytes, a median of 14,241,792 bytes and a p95 of 14,516,224 bytes in the last window. CPU in that window was 0.02267% of the machine (12 logical processors). 96 DPI. The partial data was not entered as a baseline. No further 60-minute test was run.
**B01-static-06 result.** The run was valid for 3,600.05 seconds with 3,601 closed samples and a maximum gap of 2.212 seconds. The private working set at the end of the run was 6,451,200 bytes; the median of the last five minutes was 6,213,632 bytes, the p95 6,692,864 bytes and the peak of the whole run 14,495,744 bytes. Average CPU over the last five minutes was 0.01779% of 12 logical processors. 96 DPI. The result is below the B01 threshold for this run. This is the first valid run of three; B01 is not yet declared complete. The listener status was not verified in this run; the result does not prove O01.
**B01-static-07 result.** The next run stopped at 12.04 seconds after one of 13 samples no longer met the visible-compact check. The final private working set was 14,548,992 bytes; the median was 14,356,480 bytes and the p95 14,548,992 bytes. CPU in the measured window was 0.07569% of 12 logical processors. The series is invalid and does not count as a B01 run. The log stores only a boolean for the window state, so it does not distinguish whether the cause was hiding or a size change. Cleanup succeeded; no `zenlid.exe` process was left behind.
A 20-second diagnostic with new size and visibility logging produced 21 visible-compact samples, exit 0, and left no process behind. This diagnostic does not count as a B01 run.
**Measurement mode fix after B01-static-05.** `--idle-preview` now ignores hover messages, left/right clicks and the open-panel command, so that input cannot switch the measurement to the open state. `cargo +stable-x86_64-pc-windows-msvc fmt --all -- --check`, `cargo +stable-x86_64-pc-windows-msvc test --locked -p zenlid-app` (4 unit tests and 1 smoke test), and the release build for the MSVC target passed. A native test with synthetic mouse messages kept the size at 440 × 32 for 350 ms, and the test process was closed. The first 60-minute run after the fix is recorded as B01-static-06; the result is one passing run out of the three required.

**Build with the demo listener.** A 7.045-second tool test produced eight closed samples. The tool verified that the PID owning the pipe matched the preview PID before it started measuring. The final private working set of the short test was 13,672,448 bytes. This number is not a baseline yet. Run `B01-demo-pipe-01` used the build with SHA-256 `c3228cb1593c7e792515a93abfe63162a2de4b5582ef4375774d2433f0609b01` and stored its samples in `%TEMP%/zenlid-p006-demo-pipe-01`.

**Result of B01-demo-pipe-01.** The series does not qualify as a baseline. 163 samples are available over 162.0 seconds. The benchmark CSV was not filled in.

**Not yet proven.** B01 needs repeated runs. The available listener is still synthetic, so O01, B02/B03 and O02–O06 are not validated yet. The p50/p95/p99 present intervals are still pending. PresentMon is not available, and this session does not have the Administrator or Performance Log Users rights needed to start a cross-process ETW recording. [ETW session rights documentation](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew)

**P0-06 · Start of the B01 batch, 28 December 2026, 06:49 WIB.** Repo `1687438`, x64 release SHA-256 `2ed8d928fdd342db1aa5a054ee57145cd5d8c60b2f904cc33bfd2561a24de332`. Windows 11 Pro 22631.4169, Ryzen 5 5500 (12 logical processors), 16,644,132 KiB of visible RAM, RTX 3050 with driver 32.0.16.1714, 1920 × 1080 at 165 Hz, High performance power mode. `Measure-NotchIdle.ps1 -Seconds 3600 -RequireDemoListener` ran through RTK. The first five samples recorded the closed shape at 440 × 32 pixels. This is evidence that recording started, not a B01 or O01 result.

**P0-06 · Batch stopped at 06:50 WIB.** At second 52.039, sample 53 showed that the window was not visible although its shape was still 440 × 32. The listener PID was verified, DPI 96. This build did not record why the window was hidden. The batch ended with no valid run and no preview left behind. No number from this series went into `benchmark.csv`.

**P0-04 / W02 and P0-06 · Interruption diagnostics, 28 December 2026.** A native test directly checked borderless windows on the 1920 × 1080 primary monitor and on the 1080 × 1920 second monitor at coordinates (−1080, −348). The detector treats only full screen on the primary monitor as a reason to hide. A window one pixel shorter does not trigger the detector. Windows did not give focus to the external test window; the real foreground event path is not yet proven. The smoke test checks the full screen flag, the display-off power flag, both together, and the clearing of the flags when the notch returns, without changing monitor power.

On release build `5df7b9a256eb44a88d92228f1d9c11bcd533f9e4ab889254c50999bc784b6515`, hiding the test window from outside produced `hidden_unknown` and an invalid series. A normal five-second test produced six closed samples, a verified listener and an empty reason. Both processes were cleaned up. This is a tool check, not a baseline. RTK: format, Clippy, seven `zenlid-app` tests and the MSVC release build passed.

**P0-06 · Measurement tool cleanup when preparation fails.** On Windows PowerShell 5.1 through RTK, `Measure-NotchIdle.ps1` completed a 5-second test with six samples and a verified listener. If another test process owns the listener, or `Get-Counter` returns a synthetic error, the tool rejects the run before the first sample and closes the preview it created. If a preview is already open, the tool rejects the run without closing that preview. The test that hides the window from outside keeps a partial `summary.json` with the reason `hidden_unknown`, then closes the preview. No test process was left behind. This verifies the tool and is not a baseline; the app was not changed.

## Copy this section for each run

**Run ID, date, time zone, commit and tester** —  
**Windows build, CPU, number of logical processors, GPU, driver and RAM** —  
**Monitor, active Hz, resolution, scale and power mode** —  
**Versions of Rust, CLI, Desktop and package type without identity** —  
**Isolated test profile verified** —

| Data test | Result | Notes |
| --- | --- | --- |
| Number of attempts, exit and presence of the report | — | — |
| Interactive CLI, probe and Desktop, 5-hour and weekly meters | — | — |
| Source reset and local reset | — | — |
| Counters before and after, resolution limits | — | — |
| Median and worst duration, and peak CLI memory | — | — |
| Terminal hook, Desktop and two concurrent sessions | — | — |
| Origin marker, late events and Interrupt support | — | — |
| JSONL format, duplicate IDs and subagents | — | — |

| Scenario | Samples | Memory at minute 60 | CPU over 5 minutes | Notes |
| --- | --- | --- | --- | --- |
| B01 idle | — | — | — | — |
| B02 working | — | — | — | — |
| B03 open | — | — | — | — |

| Test ID | Conditions and steps | Expected | Actual and anonymized evidence | Status |
| --- | --- | --- | --- | --- |
| U02 | Focus and transparent corners | The app underneath receives the click | — | Not tested |
| U03 | Present interval p50, p95, p99 and delays | See the visual criteria | — | Not tested |
| H04 | Latency per host, median and maximum | < 1 second | — | Not tested |

Add a row for every case that was run. The available statuses are Not tested, Passed, Failed, Blocked, or Not applicable with a reason. Do not attach raw data.

## Exit decision

- [ ] Quota is proven readable without accessing credentials.
- [ ] Local terminal and Desktop events are proven to arrive.
- [ ] The owner judges that the 165 Hz animation is smooth and click-through is correct.
- [ ] Idle memory is below 30 MB after one hour, with CPU recorded.
- [ ] Every deviation has a decision and retest evidence.
- [ ] The owner approves moving on to v0.1.

**Current decision** is to stay in Phase 0.  
**Reason, follow-up, person responsible and review date** —

## Evidence for the 1.5 expansion

Source research is complete. All of the host, media and performance tests below **have not been run yet**.

| ID | Host or condition to record | Version and result |
| --- | --- | --- |
| X01–X04 | Number of sessions, direction, interruption, FPS and DPI | — |
| X05–X06 | Native Codex CLI and Desktop, trust, identity, bucket | — |
| X07–X08 | Antigravity App, CLI, IDE, Background and quota units | — |
| X09–X11 | Spotify, browser, synthetic local material and cover timing | — |
| X12 | Overhead of each adapter and combined | — |

Keep reports separate per host and build. Record activity, attention and quota status individually. Attach only redacted evidence.

## Performance evidence 1.6

O01–O06 and X12 have not been measured yet. Record results in [benchmark.csv](benchmark.csv) per process scope, following the [procedure](PERFORMA.md). Store the host version, DPI, driver, device and power mode for each run. Reviewing the SVGs and testing the prototype logic does not prove native performance.

## Visual evidence for the empty state

- The release build was tested with `--empty-preview`; a native 96 DPI screenshot was captured with Orca.
- The empty state ring is now neutral (`#A3A3A3`, track `#414145`, stroke 3.45 DIP), matching `design/frames/12-empty.svg`; the title shows `Agents · 0` inline and the content stays centered.
- The Phase 0 footer now uses a 36 DIP pill with a `#171719` background and an inset `#2B2B2B` active tab; Agents/Music and the debug actions remain available.
- The release screenshot confirms the pill shape and the active state. Pointer clicks were not tested: Orca refused a background coordinate action that would take over the pointer.
- `Demo offline` is accurate for a preview without a listener. The full v0.1 navigation is not enabled yet in Phase 0.

## Local workspace checks

- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed.
- `cargo test --workspace` passed: 44 tests, 0 failed.
- `cargo build --workspace --release --target x86_64-pc-windows-msvc` passed.
- The Phase 0 gate stays open; these results do not prove host/Desktop events, click-through, 165 Hz animation, or a complete three-run B01 baseline.

## Automated gates and adaptive pacing

- **P0-02 / D01, synthetic:** `tools/Test-UsageReport.ps1 -SelfTest` passed without running Claude. The comparison with the Desktop meter is still pending.
- **P0-03 / H03, synthetic:** five pipe tests and the passive helper startup test passed. The release `zenlid-hook.exe` is 250,368 bytes. This does not prove event latency or the Desktop profile.
- **P0-04 / U02 and P0-05 / U03:** the release smoke test `--smoke-test` exited with 0. On the 96 DPI release window, synthetic input on the Music and Agents tabs produced 15 and 16 different region heights (including the stable size). The center point hit the notch, the two bottom corners were click-through according to `WindowFromPoint`, the left and top positions stayed fixed, and the notch did not take focus. The preview was closed. This validation does not measure present FPS or replace a physical click.
- **P0-05 / U03, pacing:** the scheduler tests cover 30, 60, 75, 100, 144, 165 and 240 Hz monitors. The targets at 60/100/165 Hz are 60/50/55 fps. Spring simulation across rates and a target change at 120 ms passed. The ring stays at 30 fps; when idle, no frame timer is active. The present and resource usage measurements have not been repeated yet.
- Format, Clippy for `zenlid-app` and `zenlid-core`, 21 targeted tests and the workspace MSVC release build passed through RTK. The release `zenlid.exe` is 341,504 bytes. This note predates the B01 measurements summarized in the final section; tests on real hosts are still pending.

### P0-03 / H01–H02 · Interruptions and late subagent hooks

- Deterministic regression: after `Interrupt` or a new prompt, a subagent request carrying a helper counter from the old turn does not reopen the notice. A valid request in the current turn still appears even when a newer parent tool event has already been received.
- Two unique synthetic profiles were tested through the Windows x64 release executable at 96 DPI. Events from another profile did not open a notice. A subagent event opened one notice, the fallback notification did not change the shape, `Interrupt` closed the notice, and `idle_prompt` did not open it again. A new prompt accepted a new request; `StopFailure` closed the notice. All nine helper processes exited with 0 and no stdout/stderr. The preview was closed.
- Format, Clippy for core, 15 Claude tests, five pipe tests, one app startup test and the app/helper release build passed through RTK. This did not run Claude, change a profile, or measure B01. It does not prove Esc behavior, `StopFailure` or H04 latency on a real host.

### P0-03 / H03–H04 · Synthetic notice latency until text appears

Windows x64 at 96 DPI. Release binaries with SHA-256 prefixes `eaaff7381b605413` (app) and `05fc8a96eb795502` (helper). The `PermissionRequest` fixture was sent through the helper's stdin on an isolated synthetic profile. All helper processes exited with 0 and no output.

| Measurement | Samples | Minimum (ms) | Median (ms) | Maximum (ms) |
| --- | ---: | ---: | ---: | ---: |
| Helper without a pipe | 12 | 16.2 | 17.8 | 24.8 |
| Helper with an active pipe | 12 | 14.7 | 16.7 | 18.3 |
| Helper launch until the text `Write permission · Review in Claude` is visible | 12 | 176.1 | 181.7 | 184.0 |

The final sample compared 657 text pixels against the stable display in a crop owned by Zenlid. The median sampling delay was 4.6 ms, the maximum 5.2 ms. No snapshots or raw payloads were stored. The preview was closed without taking over the pointer. The measurement includes the helper launch; it is not a present timestamp or host latency. The H03 evidence covers only the two conditions in the table, not a cold launch, a busy pipe or a stalled stdin. H04 for a real terminal/Desktop and B01 are still pending.

### P0-05 / U03 · Missed frame slots

- The scheduler could previously schedule a frame immediately after the UI missed a deadline. Missed slots are now discarded, and the scheduler waits one interval before the next frame. Jitter of 0.4 ms still follows the original schedule.
- Deterministic clock tests cover delays of exactly one interval, one interval plus 0.4 ms, and 200 ms. Format, Clippy for the app, five window tests, one startup test, and the MSVC release build passed through RTK.
- The 96 DPI release build transitioned from empty Agents → Music → Agents with a fixed anchor. The bottom corners remained click-through according to the Win32 hit test, and the window did not take focus. The preview was closed. This is geometry evidence, not a present or CPU measurement. There was no B01 run.

### P0-04 / W01–W03 · Release recovery with an active pipe

- A short test through RTK used the 96 DPI release Claude preview with an isolated synthetic profile. The suspend/resume messages, `WM_DISPLAYCHANGE`, and `TaskbarCreated` were sent only to the preview HWND. This did not change power, monitor settings, or Explorer.
- While hidden, the preview was moved to the second monitor. `WM_DISPLAYCHANGE` returned it to its initial position on the primary monitor without making it visible or taking focus.
- During the first suspend, a synthetic request came in through the release helper and became visible only after resume. During the next suspend, `SessionEnd` removed the old request and `Interrupt` resolved the new request. After resume, the notch returned to compact without repeating the notice. Five helper processes exited with 0 and no output; the preview was closed.
- This proves the pipe path and recovery on the release executable, not physical sleep, a real monitor change, a foreground fullscreen window, or B01.

### P0-04 · Centered footer of frame 12

- In `--empty-preview`, the pill, 176 DIP wide and 36 DIP high, sits in the center. Agents and Music show a label and a native icon that is accented when active. `Exit preview` stays separate; `Test demo notice` does not appear in the footer of the empty preview and remains available in the demo.
- The 96 DPI release build accepted synthetic clicks on Agents → Music → Agents. The icon accent follows the page, the former debug button area does not react, and `Exit preview` closes the window. A native screenshot of the Agents page was checked. Format, Clippy for the app, the startup test and the MSVC build passed through RTK. There was no B01 run and no new tab.
- The center of the preview header was aligned with frame 12. `Demo offline` was moved to the footer so that the header contains no debug status. Empty Music shows an icon, `Nothing playing`, and an explanation that the media source is not connected yet, without fake controls.
- Synthetic clicks on the 96 DPI release build confirmed that empty Agents and empty Music are both 540 × 234 DIP, that the active accent is correct, and that the exit button closes the window. The Music screenshot was checked. Format, Clippy for the app, the startup test, and the MSVC build passed through RTK; there is no media integration and no B01 run.

### P0-04 · Shared navigation for all native previews

The centered pill, icons, and tab accent are now shared by the Demo, Claude, and empty previews. The Agents header uses an inline session count. The demo controls and Claude paging sit outside the pill. Music without a source stays compact; an incoming notice enlarges the panel without switching tabs or covering options.

On the 96 DPI MSVC release build, synthetic input verified **Test limits**, **Test notice**, **Clear notice**, the Agents/Music tabs, and the exit button. With four synthetic Claude sessions, **Next** changed pages and stopped at the limit, **Prev** went back, and clicking the banner opened Agents without resolving the permission. The Demo and Claude snapshots were checked. The empty preview stayed at 540 × 234 DIP on Agents and Music. All previews were closed. Format, Clippy for the app, the startup test and the release build passed through RTK. There is no media integration, no tab from a later stage, and no B01 run.

### P0-04 · Passive permission notice of frame 02

The compact 480 × 72 DIP notice uses a static ring on the left, a white title, the session alias and tool below the title, and `Review in Claude` on the right. The question request type has its own title. A Desktop or terminal origin is not shown without evidence. The demo is still marked as synthetic. A notice that appears while the panel is open still uses the old banner.

The 96 DPI release build showed the Bash, AskUserQuestion, and synthetic demo notices in a 480 × 72 pixel area. All three native screenshots were checked; the title and action match each type, with no clock or decision buttons. The setup did not run Claude and did not change the user profile. Format, Clippy for the app, the startup smoke test, and the MSVC release build passed through RTK. The smoke test clicked the action area on the right: an old click does not follow a change of source, and a new click opens Agents without resolving the permission.
On the release executable with two synthetic requests, clicking `Review in Claude` opened Agents and both sessions stayed visible. After the first `SessionEnd`, the banner for the second request was still shown. After the second `SessionEnd`, the panel returned to the state without sessions and the banner disappeared. The preview was closed.

### P0-04 · Agents panel of frame 03

The Demo panel shows one front card above two decorative layers, with two compact sessions below it. Each session can still be selected, pinned, and used to simulate a notice. While a notice is pending, the list moves below the banner. The banner does not resolve the request; once the queue is empty, the pinned session returns to the front. The passive Claude panel still uses a list and pagination.

On the 96 DPI MSVC release, a synthetic native test verified the three layer colors, that clicking a decorative layer does not change the selection, compact session selection, the pin at the top of the controls, panel scrolling and pin protection, and pin recovery after the notice is closed. The smoke test checks that clicking the banner does not change the queue. The screenshot was checked and the preview was closed. Format, Clippy for the app, the startup test, and the release build passed through RTK. There was no test on a real host and no B01 run.

### P0-06 · B01-static-08

A 3,600-second B01 run on the Windows x64 release, 96 DPI, 12 logical processors. The demo listener was verified to run under the same PID as the main process. The series is valid: 3,601 samples, no samples outside the closed state, maximum sample delay 1.201 seconds.

The private working set at the end of the run was 3,215,360 bytes; the median of the last five minutes was 2,936,832 bytes, the p95 and peak of the last five minutes were 5,382,144 bytes, and the peak of the whole run was 13,996,032 bytes. CPU over the last five minutes was 0.265625 seconds, or 0.00738% of machine capacity. Executable SHA-256 `89d4bfa5b83a87dc2cba10545e5cec0c97ed647d9edba594e448236d360d0b14`.

This run meets the B01 threshold as the second of three samples. B01 is not finished; one more valid run is still needed. P95 present was not measured.

The next attempt stopped after 3,509 seconds because the app classified the foreground window as `primary_fullscreen`. This classification does not prove that the app was really fullscreen. The demo listener was verified; 3,510 samples were recorded, with one sample outside the closed state. The series is invalid and does not count toward B01. The final working set was 3,616,768 bytes and CPU over the last five minutes was 0.02995%; these partial numbers are not a baseline result. P95 present was not measured.

The second repeat also stopped, after 1,618 seconds, with the classification `primary_fullscreen`; the listener was still verified and one sample left the closed state. The actual fullscreen status was not verified. The series is invalid and the partial numbers do not count toward B01.

### P0-04 · Click-through attempt with Orca

The release notch ran at the primary position (679, 0) with an HWND size of 562 × 326. A temporary test target was placed underneath it, at a position in the bottom-left corner of the notch that should be click-through. Orca refused to bring the PowerShell target to the foreground (`window_not_focused`); no pointer input was sent. Physical click-through is not proven and does not count as passed. The preview and the test target were closed; the temporary script was deleted.

`tools/Test-NotchClickThrough.ps1` ran through RTK. The preview opened but was hidden after the classifier labeled the foreground as a window without a caption covering the primary monitor. This does not prove actual fullscreen. The script cleaned up the preview; the harness did not reach the marker click, so click-through is still not tested.

## A1, A2 and the desktop classifier

**28 December 2026.** The owner approved two new rules in `AGENTS.md`: continue without confirmation, and A1/A2 purely in core while Phase 0 waits for manual tests.

**Classifier.** The `explorer` desktop window with class `WorkerW` was measured without a caption and spanning all monitors (-1080,-348 to 1920,1572). The classifier excluded only `GetDesktopWindow` and `GetShellWindow` (`Progman`), so `WorkerW` in the foreground counted as fullscreen. The `WorkerW` class is now excluded and tested with a synthetic window of the same class. Suspected, not yet proven: this caused the two B01 interruptions and the hidden harness.

**A1.** `limits.rs`: parsing of the `/usage` report and the status line, merging per window with sequence numbers, ages of 15 minutes and 6 hours, `checking` after a reset, 70/90 thresholds, recovery notice. **A2.** `claude.rs` now produces permission, finished (> 30 seconds) and failed notices; `notices.rs` orders the queue and handles the 6-second display time. All of these are synthetic fixtures. When this note was written, neither was wired into the UI yet and `limits.json` was not written yet; the [v0.1 integration](#v01-dev--a1a7-integration) completed this. This is not evidence for D01–D03 or H01–H04 on a real host.

`cargo fmt --check`, clippy `-D warnings`, all workspace tests (35 core, 12 app, 5 hook, 2 startup) and the MSVC release build passed through RTK.

## v0.1-dev · A1–A7 integration

**29 December 2026 (UTC+7), Windows 11 x64 build 22631.4169.** Local MSVC build on the 1920 × 1080 primary monitor, 165 Hz, 96 DPI. `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --all-targets -- -D warnings`, `cargo test --offline --locked --workspace` (96 passed, 0 failed) and `cargo build --offline --locked --workspace --release --target x86_64-pc-windows-msvc` passed through RTK. `zenlid.exe` is 1,024,000 bytes, `zenlid-hook.exe` 455,680 bytes and `zenlid-settings.exe` 528,384 bytes. The helper size meets the H03 limit; this is not a latency measurement.

**A1–A4.** Isolated synthetic `CLAUDE_CONFIG_DIR` profile, app data and CLI. Connect twice, events through the release helper, Disconnect. The panel showed 62% for five hours, 41% weekly and 36.5 thousand session tokens from synthetic JSONL. Tests at 79% and 91% showed different threshold colors. The permission notice came before the threshold notice. After resolution, the session went back to working. After Disconnect, the panel asked for a connection again. This does not prove compatibility with a real CLI or Desktop.

**A5–A6.** Native window with synthetic input: closed 440 × 32, permission 480 × 72, detail 540 × 304, two sessions 540 × 420 and no connection 540 × 234 pixels. Switching between Music (540 × 280) and Agents worked. Disabling Music returned the panel to Agents. The seven Settings pages were opened. Save on Display changed the app scale to 125% without a restart (550 × 40 after the transition). The Windows DPI did not change. This test did not change startup, control a player, or measure media latency.

**A7.** `tools/Measure-NotchIdle.ps1 -Scenario B01`, `B02` and `B03` with `-Seconds 5` and separate output directories: six samples each, `runResult=diagnostic`. SHA-256 of `zenlid.exe`: `93094219920f606a94a1d56c7bf7f86574225795fdefbdefadbfc032ce097299`. All three used a synthetic load. These results support no conclusion about five-minute CPU, one-hour RAM or 14-day stability.

**A6 · Tray icon, 29 December 2026.** Live mode adds an icon to the Windows notification area. A left click opens Settings, and a right click opens the same menu as the notch. On the release build of `zenlid.exe`, 1,027,072 bytes, synthetic click messages opened Settings and the menu. A second click did not add another Settings process. The icon was still there after `TaskbarCreated` and disappeared after an exit with code 0. The hash and the A7 diagnostics above come from the build before this icon. Physical clicks, Settings focus after a physical click, and the appearance of the icon in the taskbar have not been tested yet.

**A1, A4 · Real profile, 29 December 2026.** At the owner's request, `zenlid-hook.exe connect` ran on the default profile with Claude Code 2.1.358 (npm). Eleven handlers were added. The old hook groups and the other keys in `settings.json` did not change, and the backup is identical to the original file. Real events were received with an unknown host. The five-hour, weekly and weekly per-model limits were read from `/usage`.

The first read failed for two reasons. The probe folder contained an empty subfolder left over from `tools/Test-UsageReport.ps1`; that subfolder was deleted. In addition, the app always set `CLAUDE_CONFIG_DIR` for the CLI. When that variable was set to the default profile, `claude auth status` returned null for `email` and `orgId`, so the login was rejected. The app now passes the variable on as is. The numbers have not been compared with Claude Desktop yet.

**A3 · Tokens and cost, 29 December 2026.** A separate script recounted 2,450 messages from 11 JSONL logs in the real profile, without using Zenlid code. Tokens and estimated cost for the active session, today and the five-hour window equal the numbers in the panel. The same price table was used, so this proves the summation, not the correctness of the prices. The logs were processed in memory; message contents were not displayed or stored.

**A4 · CLI discovery.** An npm installation puts only a shim in `PATH`, so `claude.exe` previously had to be selected manually. The search now also checks `node_modules\@anthropic-ai\claude-code\bin\claude.exe` in each `PATH` folder. Without `cli_path`, `zenlid-hook.exe version` found 2.1.358.

**H03–H04 · Latency, release build, isolated profile.** Time was measured from outside the process, including creation of the helper process.

| Measurement | Samples | Median | P95 | Maximum |
| --- | ---: | ---: | ---: | ---: |
| Helper, app not running | 60 | 17.6 ms | 22.4 ms | 24.1 ms |
| Helper, app running | 60 | 18.0 ms | 21.6 ms | 23.2 ms |
| Permission request until the notch shape starts to change | 20 | 47.5 ms | 54.3 ms | 56.0 ms |

The helper meets the 50 ms target and is 456,192 bytes. The last row observes the window region with synthetic events, not the present of the first frame or the host delay.

**Load on the real account.** Over 60 seconds at minute 8 with one working session: CPU 0.24% of machine capacity, private working set about 19.3 MB and a constant 616 handles. The process has 57 threads; 55 were created in the first 10 seconds and the number did not grow. This is a short sample, not a B02 run.

**M01 · Real player.** The Music page showed the cover, title, artist, timeline, volume and controls from Rustify, then switched to the next song. The switching time was not measured and no control was pressed.

**Owner confirmation, 29 December 2026.** After being asked to check physical clicks on the tray icon, the Music buttons and whether the limits match Claude Desktop, the owner reported that everything was fine. The report contains no numbers, versions or details per step, and used the real profile.

**A5 · Notch appearance and motion, 29 December 2026.** Live mode now follows frames 02–05. Navigation uses an icon pill, Music uses transport icons and a cover with rounded corners, and Agents uses session cards and limit bars. The panel height follows the content up to 420 DIP. Notices push the page content down and no longer cover it. New motion: content fades in over 180 ms, limit bars fill over 500 ms, control highlights take 120 ms, and a new song or cover fades in. All of it stops by itself and does not run when Windows animations are off. The sound indicator uses a decibel scale, because players at low volume previously looked still.

Checked on the release build through snapshots: the real account with Rustify, six synthetic sessions, permission notices inside and outside the panel, and app scales of 100% and 150%. Synthetic clicks on tabs, list pages, session selection and pin hit their targets. CPU was 0.22% over 10 seconds with the panel open, six sessions and music playing. Not checked yet: highlights with a real pointer, dragging the timeline, high contrast, Windows animations off and the present interval.

**A6 · Settings appearance, 29 December 2026.** The Settings window follows frame 11: one card per setting, sliding toggles, icons in the sidebar and input fields with rounded corners. The controls are still the native Windows checkbox, radio and edit controls; only their drawing is replaced through GDI+. The meter choice changed from a list to three segments. The icon data is shared with the notch from `zenlid-core`.

Checked on a release build on a separate Windows desktop with an isolated profile, 96 DPI. All seven pages were opened. The toggle slides in about 120 ms, Space changes the toggle, the right arrow moves the segment, and Tab moves between controls. Out-of-range numbers are rejected without writing the file; valid values are saved. GDI objects stayed at 25 after 180 page changes. Not yet checked: other DPI values, high contrast, screen readers and Windows animations turned off.

**A5 · Match with the design, 29 December 2026.** The live layout now uses the coordinates, colors and font weights from frames 01–05 and 12. Text uses the weight axis of Segoe UI Variable, not the nearest weight. Agents is split into a list and a detail view; a single session opens the detail view directly. The limit bars and edge arrows that are not in the design were removed; arrows appear only when the pointer comes near. Tabs for later versions and the lyrics icon are still not shown because their features do not exist yet. Token details, reset times and per-model limits appear when a column is hovered.

The ring and equalizer are driven by DirectComposition. During transitions, both are painted inside the frame with the same phase. A card change moves the position and color of every layer continuously. Consecutive screenshots on a 165 Hz monitor showed a change in almost every sample, with samples about 6 ms apart. This is not a present measurement. CPU was 0.16% over 8 seconds with three rotating sessions and music playing. High contrast, scales other than 100% and Windows animations turned off have not been checked on this view.

**A5 · Music controls follow source capabilities.** The artist name and source form a second click area for switching sources. Shuffle and Repeat stay in place when they are not supported, but they are dimmed and cannot be clicked. The timeline is shown only if the source supports seek and the duration is valid. On a release build with an isolated profile, a synthetic click on the name switched the 540 × 280 panel to a silent PCM player. With a fixture player that reports a duration without supporting seek, the timeline is not shown. The arrangement and positions of the buttons stay the same. Format, Clippy for `zenlid-app`, nine dashboard tests, and the MSVC release build passed through RTK. The user's player controls were not pressed; this result is not evidence of latency or of M01–M02 compatibility.

**A5 · Music sources (K25).** On a release build with an isolated profile, Windows registered a transport session from a silent PCM fixture in PowerShell. With other sources ignored, the panel still shows `Nothing playing`; without the fixture ignore list, Rustify is still shown without an extra switch source button. Synthetic tests also confirm that VoiceMeeter, terminals, and louder games do not win over Spotify or a browser. Format, Clippy for `zenlid-app`, eight media tests and the MSVC release build passed. Apple Music and Spotify were not run in this native check.

**A6 · Grouped Settings.** The reference layout was adapted with Zenlid icons, a compact sidebar, About at the bottom, and cards that hold several rows with dividers. Only the seven v0.1 pages are shown. The Display diagram explains the position on the primary monitor without adding a monitor picker. On a release build on a separate desktop, with an isolated profile at 96 DPI, the client area is 652 × 552 DIP and all pages were reviewed through captures. Space changes the toggle, the right arrow selects Weekly, a size of 99% is rejected without writing the configuration, and Save and Reload keep valid values. Format, Clippy for `zenlid-settings`, two Settings tests, and the MSVC release build passed. High contrast and other DPI values were not tested on this view.

**A6 · Claude Code icon.** The sidebar takes the official icon embedded in the local `claude.exe` without running the CLI. A capture of General at 96 DPI shows the official orange icon. With a synthetic CLI location that does not exist, the sidebar uses the Zenlid vector icon. Both isolated profiles passed the checks for the seven pages, keyboard navigation, validation, Save and Reload. Format, Clippy for `zenlid-settings`, two Settings tests and the release build passed again after the icon change.

**A5–A6 · Compact notch and fullscreen reveal (K26).** MSVC release build at 96 DPI with an isolated profile: idle notch 176 × 26 pixels, active session notch 353 × 26, and empty panel 433 × 188. A temporary borderless topmost window triggered the hide through Windows notifications without injecting a refresh message. A synthetic pointer at the side of the top edge does not open the notch. Hovering the center opens the panel after the dwell; the panel sits above the fixture without taking focus, stays open while the pointer is inside, then hides again when the pointer leaves. Minimizing the fixture brings the notch back. Monotonic time tests check the 200/400 ms limits; the actual visual time was not measured. Format, Clippy for app/core/Settings, the shape and motion tests, dashboard, visibility, native startup, Settings and the release build passed. B01–B03 have six samples each within five seconds (`diagnostic`), not a baseline. Exclusive fullscreen games have not been tested.

**A6 · Hide when idle (K27).** MSVC release build, isolated profile, 96 DPI, Music turned off. With the 1 minute choice, the 176 × 26 pixel notch hid about 59.7 seconds after the cursor was moved away. Hovering the side of the top edge does not open it; hovering the center opens the panel without changing focus, and the panel hides again after the pointer leaves. Synthetic events for a new session and a permission request bring up the notch, and the notch stays while a session is working or a request is waiting. A second launch opens the panel. When idle and covered by a fullscreen app, a new session does not bring up the notch until fullscreen ends. Selecting Off brings it back without a restart. After the first case, the end of the countdown was triggered with a synthetic timer message. While hidden, the process used 15.6 ms of CPU in 10 seconds; this is a quick check, not a baseline. In Settings, the initial value is 5 minutes, the right arrow selects 10 minutes, and Save writes it. Format, Clippy for the workspace, the core configuration tests, the app, hook and Settings tests, and the release build passed. Waking because of music was only tested through unit tests.

**B2 partial · Countdown (K28).** MSVC release build, isolated profile, 96 DPI. The 433 × 210 pixel Timer page was reviewed when ready, running, paused and with a notice on top. A 1 minute countdown finished 59.76 seconds after the Start click according to the test script. The reopened app continues the remaining time from `timer.json`; a timer that ran out while the app was closed shows the notice immediately. Behind a fullscreen window, the timer finishes without bringing up the notch and its notice appears after fullscreen ends. The notch does not hide due to idle while the timer is running. With an active player, the remaining time is shown as a line at the bottom edge. The wheel over the ring changes the minutes. Turning off Show Timer stops the timer. CPU time over 10 seconds of a running countdown on the closed notch was below the 15.6 ms measurement resolution; not a baseline. Format, Clippy for the workspace, 60 core tests, 43 app tests, 13 hook tests, 2 Settings tests and the release build passed. The PC was not put to sleep, so F01 is not yet met.

The owner reported that the initial sound was only a built-in Windows sound. The timer now uses its own tones, computed at run time: three rising notes, twice, about 2.8 seconds. On a release build, the audio session meter of the Zenlid process read a peak of 0.5 and two note sequences when the timer ran out. With Notification sounds turned off, that session stays silent. Other notices still use Windows sounds. The same gates passed again with 61 core tests.

**B3 · File shelf (K29).** MSVC release build, isolated profile, 96 DPI, with a synthetic cursor and real OLE operations. Dragging a file from the test window and from File Explorer to the notch opens the 433 × 210 panel on the Shelf page. A source that offers Copy, Move and Link gets only Copy accepted, and the original file remains. Dragging an item to an Explorer folder copies it. With Shift, the file moves and the item disappears from the shelf. Dropping on the notch itself is rejected, and Esc cancels without changing the contents. A renamed file is shown as `Missing`. Double-click, Show in folder, Copy, Copy path, Remove, the delete button, scrolling ten items, the item limit, Remove after dragging out, turning off Shelf and the contents after reopening the app all work as expected. Clear all empties the shelf without deleting the original files. When the notch is hidden due to idle, holding a file at the top edge opens it and the notch hides again afterwards. Settings rejects a limit of 31 and saves 12.

Loading the first preview can take more than one second because Windows loads Explorer components, so the file status is sent first. Those components stay in the process: in one session, the private working set was 15.5 MB when just opened and 29.9 MB after the shelf was used and then emptied. This is a quick check, not a baseline. F02 is not finished: browsers, Discord, VS Code, network files and apps running as administrator have not been tested.

**B4 · System (K30).** MSVC release build, isolated profile, 96 DPI, 12-thread Ryzen, one NVIDIA GPU and four fixed drives. With 6 load processes, `% Processor Time` read 68.8% while `% Processor Utility` read 82.9%, so CPU uses utility. Three consecutive captures showed CPU at 73, 74 and 75%, while `Get-Counter` read 73.8, 74.1 and 74.3%. GPU showed 6, 11 and 13%, while the sum of the 3D engines at nearby seconds was 5.2 to 13.8%. A steady disk write of 20 MB/s was read as `W 20 MB/s`, while the Windows counter read 19.5 to 20.3. Memory was 64% compared with 63.9% from WMI, and the space on all four drives matched after rounding. The comparison was with Windows counters, not the Task Manager window. Clicking the Disk card switches drives. CPU at 100% is shown in red.

The measuring thread exists only while the page is visible: it disappears when the panel is closed, when the notch is hidden due to idle, and when Show System is turned off, then returns when the page is opened. While open, the process used about 47 ms of CPU in 10 seconds; after closing, 0 ms in 8 seconds. The private working set was 17.9 MB before and 23.8 MB after one session. This is a quick check, not a baseline. The first opening waits for Windows to load the counters, while later ones show numbers about 0.15 seconds after the panel opens. Switching between two GPUs and a GPU without counters were only tested through unit tests.

**B2 · Pomodoro (K31).** MSVC release build, isolated profile, 96 DPI. Phases were sped up by writing an end time a few seconds ahead in `timer.json`, so the full 25 minutes were not waited out. The second completed focus shows `Focus done · take 5`, raises today's count from 25 minutes and 1 session to 50 minutes and 2 sessions, then Start break begins the break. The fourth session offers a 15 minute break, and after it the round returns to session 1. With automatic start, the break runs immediately. A phase that ended an hour earlier while the app was off is counted as finished, but the next phase does not start. Session 6 of 8 and a running focus stay intact after the app is reopened. Reset restarts the phase, New round restarts the round. An old `timer.json` file opens as Countdown. Settings rejects a focus of 4 minutes and saves 50 minutes, 8 sessions and automatic start. Format, Clippy for the workspace, 75 core tests, 48+1 app tests, 13 hook tests, 2 Settings tests and the release build passed. The core tests run a full round of four sessions, pauses, a day change and a phase that passes during sleep. The PC was not put to sleep, so F01 is not yet met.

**B5 · Weather (K33).** MSVC release build, isolated profile, 96 DPI, real requests to Open-Meteo for Bandung and New York as sample cities. The page shows the temperature, condition, high and low, and six hours in the city's local time. The closed notch shows an icon and temperature in place of `Idle`. All icons, negative temperatures, Fahrenheit and night were reviewed with synthetic data. The network of the test process was blocked with a Windows job rate limit: data from five hours ago is still shown with `Offline · Updated 5h ago` and disappears from the closed notch; without data, `Weather unavailable` is shown. When weather is turned off, the thread and `weather.json` disappear and there were no TCP connections during about eight seconds of observation. Changing the city fetches new data immediately. CPU at rest was 0 ms in 15 seconds and the private working set was 16.6 to 17.1 MB; this is a quick check, not a baseline.

In Settings, a real search for `Bandung` gives three different results, selecting one fills in the coordinates, a name that does not exist and a dead network give clear messages, and a latitude of 95 or a city that has not been selected is rejected. This test found that Settings stopped when a result was selected, because an empty button label was passed to `DrawTextW` with an invalid address. The fix is in the shared label function. Format, Clippy for the workspace, 80 core tests, 49+1 app tests, 13 hook tests, 2 Settings tests and the release build passed. Automatic location from Windows has not been run because it needs the owner's permission, so the part of F04 about denied permission is not yet met. Recovery after PC sleep and the 30 minute refresh have not been waited for either.

**B7 · Tab order and toggles (K34).** MSVC release build, isolated profile, 96 DPI. The Up and Down buttons move a tab, focus follows that tab to the end of the list, and the order is saved without pushing `tasks` out of the list. The toggles on the Tabs page and on the feature pages follow each other. A tab hidden manually is shown as off, does not change when saved, and appears again after it is turned on. Turning on Weather without a city and then pressing Save opens the Weather page with a clear message. The notch shows the order `timer, agents, music, system, weather, shelf` as configured. With all features off, the media, limit, transcript, pipe and weather threads stop and only `zenlid-services` remains of Zenlid's named threads; the process used 15.6 ms of CPU in 8 seconds. This is a quick check, not a baseline. Format, Clippy for the workspace, 81 core tests, 49+1 app tests, 13 hook tests, 2 Settings tests and the release build passed.

The owner reported that the weather did not appear. The configuration showed Use Windows location on but Show Weather off. Selecting a city or the Windows location now also turns on Show Weather. A Settings test on the release build checks both; Clippy and the Settings tests passed.

**B1 · Lyrics (K35).** MSVC release build, isolated profile, 96 DPI, a purpose-built player with a silent file and real requests to LRCLIB. Song text is not recorded here. Four line changes were off by 0–20 ms from the LRC times relative to the player position. Clicking an earlier line moves the song to that line. A video-style title with `(Official Video)` and a VEVO channel name find the same song. Songs without lyrics, instrumentals, lyrics without timing and their scrolling, and the closed notch with a long line are shown as designed. With a deliberately wrong server address, the page shows `Lyrics unavailable. Zenlid will try again.` Turning off lyrics stops the `zenlid-lyrics` thread without restarting the music. CPU was 94 ms in 5 seconds with the panel open; this is a quick check. The toggle is saved through Settings. Not yet tested: `Retry-After` from the server, Spotify, browsers, the 10 songs for M03, and other DPI values.

**M01/M02 · Late song and pause.** The owner reported that the title and pause button changed late. With Rustify, a Windows media session object that has been held for a long time lags by about 10 seconds for status, and so does its title change notification. A session from a new `RequestAsync` is already correct within 20–50 ms, and `TryGetMediaPropertiesAsync` gives the new title in 148 ms. Zenlid now reads a new session after every notification or command, and once per second while there is a player (5 seconds if there is none). After a click on Next, the title in the notch changes in 296 ms, previously 10,153 ms. After a pause from the notch, the play icon was already visible in a capture 1.5 seconds later; the first image change happened at 18 ms. Pause and play from outside the notch were visible after 601 and 791 ms. The song duration and position still wait for the player. App names no longer use the `.exe` suffix. One measurement per case, not statistics; Spotify and browsers have not been measured.

**X2/X3 · Codex, Antigravity and omp (K37).** Release build, all profile folders isolated. Codex CLI 0.180.0 and omp 19.8.15 were actually run against a fake model server on the same PC, without an account: the notch changes to Working when a prompt arrives and goes quiet again after the session ends. The Codex test used `--dangerously-bypass-hook-trust`; the trust flow through `/hooks` has not been tested. The Antigravity hook was run through `cmd.exe` with a payload that follows its documentation, not yet through the app: PreInvocation, a question and its continuation are shown correctly, and the helper answers `{}`. Five sessions from four agents are shown together with their own marks and colors. Connect and Disconnect were tested in Settings, and the hooks of other agents did not change in the tests. Not yet tested: real permission requests, subagents, Codex Desktop, and the Antigravity App and IDE.

**B1 · Karaoke.** Some songs on LRCLIB have a time for each word. On one line of five words, the bright part follows the word times, including the last word, which is held long. Songs without that data use an even pace. Process CPU was 188 ms in 6 seconds with lyrics shown in the closed notch and 234 ms with the panel open; this is a quick check.

**Music layout.** Lyrics, volume and switch source are to the right of the title, so the five player buttons are always symmetrical even when the player does not provide volume. The timeline is centered on the play button and all edges align at 20 DIP. Songs without lyrics use a 314 DIP panel. Reviewed at 125% notch size with one and two sources; the volume icon looks correct with a browser player.

**B1 · Lyrics toggle in the notch.** Release build, isolated profile, 96 DPI, real cursor on the button. One click opens three lines, saves `online_lyrics` and starts the lyrics thread; the next click reverses all of it without closing the panel. Five quick clicks end in the correct state. With a configuration from a newer version, the file does not change. A Settings window that is open refuses to save until Reload is pressed; this existing behavior was not retested.

**B1 · Per-song sync correction.** The correction moves in 100 ms steps within a ±5 second range, is applied to the lyrics highlight, word animation and seek, and is restored when the song changes. Config stores a non-cryptographic fingerprint and the correction value, not the song name or lyrics text. Synthetic tests check the limits, song changes, value restoration, the fingerprint and the config round trip. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (164 tests), and `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. The visual check of the notch has not been repeated; M03 with 10 real songs is still waiting for the owner.

**B1 · Seven-line focus view.** Synthetic tests check the toggle button, the panel height 366→470 DIP, the mapping of the first/middle/last line to seek, and the return to three lines when the song changes. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (165 tests), and `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. A visual smoke test has not been done; M03 is still waiting for the owner's test on 10 songs.

**K38 · Shape, motion and new pages.** Release build, isolated profile, 80% scale, 96 DPI, 29 December 2026. The resting, minimal and in-use notch and the pill style were reviewed over a light background; the shoulders are curved and the edges are smooth. A 60 fps recording during hover shows the notch growing first, then the panel opening and the header, content and navigation dots appearing in sequence. The dots turn into icons when the cursor comes near. Process CPU was 0 ms in 4 seconds at rest, with the ring spinning and on the Agents, Music and Focus panels; closed with a timer it was 31 ms. The recording resolution is about 16 ms, so this is a quick check and not a replacement for B01–B03. The frame rate at 165 Hz has not been measured.

**A5 · Switching Settings pages.** The owner's video shows controls disappearing one by one over about seven frames at 30 fps. In a 60 fps recording after the fix, seven page switches each had only one frame of change. The old Settings harness passed without changes.

**X2/X3 · Limits of other agents (K39).** Codex CLI 0.180.0, `agy` 1.6.4 and omp 19.8.15 were actually run through a release build; the percentages for Codex, Gemini, and the Claude account in omp are shown on the Agents page. `agy usage --json` reported zero tokens and zero turns. Only the percentages and reset times are kept. Codex and omp were also tested with mock CLIs for 100%, the red color and account selection. The real omp with a fake model server shows the limits of the provider in use, not of another provider. Closing Zenlid while a check is running finished in 0.04 seconds with no processes left. Not yet tested: the Antigravity five-hour window, accounts that are not logged in and Codex Desktop.

**B2 · Focus, Stopwatch and Timer.** The 45 minute choice is saved to the settings. The Stopwatch keeps counting after Zenlid is closed and reopened. PC sleep has not been tested.

**B5 · Weather.** A real Open-Meteo response for Jakarta is shown in Today, Tomorrow and 7 days. A saved forecast from an old version is ignored and requested again.

**B2 · Resume after sleep.** If a Focus phase passes while the system is suspended, resume evaluates the deadline immediately without starting an automatic break, even when the delay is only 300 ms. The timer postpones completion during suspend so that an old wake timer does not process the phase before resume; normal auto-next is still tested separately. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (167 tests), and `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. The PC was not actually put to sleep; F01 is still waiting for the owner's test.

**B3 · OLE drop.** The result of `IDropTarget::Drop` now reports Copy/Link only after getting at least one path; an empty result or a failed `GetData` rejects the drop so that the source does not receive a false success signal. A synthetic test covers the empty condition. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (168 tests), and the MSVC release build. Cross-app F02 is not finished: browsers, Discord, and VS Code are waiting for manual tests.

**B4 · F03 limits.** The existing B4 evidence compares readings with `Get-Counter`, not Task Manager. The comparison for a difference of ≤5 points under stable load, two physical GPUs, and devices without GPU counters have not been done. Synthetic tests already cover selecting the busiest GPU and missing GPU readings; that does not replace device tests. There are no code changes because no implementation gap separate from hardware acceptance has been found.

**Bug · Hover after idle.** The cause was that `apply_visibility(false)` always replaced `NotchMotion` with the target shape, even though opening from the top edge had already done a `retarget` and started the animation. The reset is now done only when the notch is hidden; when it appears again, the transition that was already directed keeps running. The unit regression test and all Rust gates passed: 169 workspace tests, Clippy, fmt check, and the MSVC release build. The visual motion in a desktop session has not been reviewed again.

**B6 · Permission decision limits.** H05–H06 in `docs/PENGUJIAN.md` are explicitly in v0.5 and test direct decisions in the host. The PRD designs direct decisions only for Claude v0.5; the current feature remains a passive preview. The old roadmap claim that H05–H06 passed for every host is not supported, so the status was corrected to gated for v0.5.

**Notch closing animation.** The shrink spring was changed from response/damping 0.32/0.92 to 0.42/0.88. A simulation of the equation for the maximum 420 DIP panel estimates that the settle time goes from 584 ms to 752 ms. A regression test confirms that the motion is still in progress at 600 ms and finishes within 800 ms. Passed: fmt check, Clippy for the workspace, 170 workspace tests and the MSVC release build. The visual motion on the desktop has not been reviewed again.

**Source end, Settings and clock transitions.** The end of music from Compact to CompactIdle still uses the spring; a unit test shows the width between 244 and 500 DIP after 200 ms, then settling at 244 DIP within 800 ms. The idle peek now shrinks before it is hidden; fullscreen and the reduced-motion preference remain immediate. Settings uses a 220 ms center entrance and an 18 DIP/180 ms page slide; the idle clock is centered and bolder, and the hover header clock was moved to the center. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (173 tests), and the MSVC release build. The native animations have not been reviewed directly on the desktop.

**A2/H03 · Synthetic pipe tests.** `rtk cargo test -p zenlid-hook pipe::tests` passed 6 tests and `rtk cargo test -p zenlid-hook --test startup` passed 2. This completes the automated evidence for the helper/pipe; it does not prove the Desktop/terminal host or H04 latency.

**A2/H01–H02 · Synthetic sessions and queue.** `rtk cargo test -p zenlid-core claude::tests` passed 17 tests; `rtk cargo test -p zenlid-core notices::tests` passed 2 tests. The coverage includes request priority, deduplication, work age, child sessions, late updates, and how long notices are shown. These results do not measure real host events or the latency until a frame is shown.

**A1/D01–D03 · Synthetic limits.** `rtk cargo test -p zenlid-core limits::tests` passed 12 tests for full/partial/null/empty/corrupt/new-type reports, stale responses and ages of 15 minutes/6 hours, the 70/90 thresholds and recovery after reset. This proves the synthetic reducer/parser, not a match with real host quotas.

**A3/D04–D05 · Synthetic aggregation.** `rtk cargo test -p zenlid-core tokens::tests` passed 4 tests: the last valid copy per ID, corrupt/duplicate lines and index capacity, models without a price, day boundary/reset changes, and the number format limits 999/1k/999M/1.0B. The day boundary shift is simulated through the input local epoch; it does not test a Windows time zone change or real user files.

**A4/C01 · Idempotent connection.** `rtk cargo test -p zenlid-core claude_settings::tests` passed 4 tests. New tests confirm that a second Connect does not rewrite, that Disconnect removes only the Zenlid group, and that hooks, statusLine, other fields and key order are preserved. The user's profile was not changed; this is synthetic evidence.

**A4/C03 · Synthetic compatibility.** The `claude_settings` tests cover old CLI versions and the version limit, helper paths with spaces/Unicode, and preserving foreign handlers and status lines or rejecting ambiguous changes. `rtk cargo test -p zenlid-core claude_settings::tests` passed: 4 tests. The real CLI was not run and the user's profile was not changed; actual host compatibility is still not proven.

**A4/C02 · Synthetic save failures.** Tests confirm that corrupt JSON, conflicting staging, an exclusive lock, and the read-only attribute reject the save without changing the configuration. Two parallel saves from the same snapshot produce exactly one winner; the stale snapshot test still prevents the latest changes from being overwritten. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (176 tests), and the MSVC release build. Not yet tested: a DACL that denies access and a writer from a separate process.

**A6 · Settings, outline and cross-host meters.** The sidebar and palette were returned to the previous style; the subtitle that overlapped the heading was removed (48–66 DIP overlapping at y=64). The Other agents page shows Zenlid vector marks for Codex, Antigravity and Oh My Pi. The notch uses the internal marks; the outer ring spins only for a `Working` session that is shown. The dark/light preview and `display.outline`, on by default, remain. The 1 DIP notch outline uses `#77777D`; high contrast uses the system text color. Passed `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (177 tests), and the MSVC release build to `target/verify`. The native UI has not been visually reviewed again.

**Bug · Hide on borderless fullscreen.** The old detector rejected every window with `WS_CAPTION`, even when its client area covered the monitor. Detection now maps the client area to screen coordinates and checks how much of the monitor it covers; an ordinary captioned window still does not qualify when its client area is smaller. The test `visibility::tests::borderless_window_only_suppresses_the_notch_on_its_own_monitor` covers both conditions. Real games have not been tested manually.

**A5 · Vector agent icons from SVG (K40).** The four active agent icons (`Claude`, `Codex`, `Antigravity`, `Omp`) were converted from `assets/agents/*.svg` to `Step::Cubic`/`Line`/`Move`/`Close` in `zenlid-core/src/icons.rs`, with fill-only even-odd rendering in Direct2D and GDI+ (Settings). `live_minimal` and `live_compact` use `Renderer::orbit` (radius 7 DIP without a center dot) with an 8.5 DIP icon inside it. The other agent SVGs (`openai-chatgpt.svg`, `cline.svg`, `cursor.svg`, `opencode.svg`, `roocode.svg`) are kept in `assets/agents/` for upcoming adapters. Passed: `rtk cargo fmt --all`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (177 tests), and `rtk cargo build --workspace --release --target x86_64-pc-windows-msvc`. The pixel output on the desktop has not been visually reviewed again.

**P0-04/A6 · Notch and Settings.** The owner's screenshot showed speckled-looking outline joins at the notch shoulders, a truncated idle date, and a clock shifted off center. The outline now uses a single 1 DIP Direct2D path cached per geometry. CompactIdle keeps the date on the left, the clock exactly in the center, and status/weather on the right; the Compact fallback and CompactIdle without a dashboard also center the clock. Minimal still shows only the clock. Settings follows the design palette; navigation icons are now monochrome, except the official Claude logo; controls remain native. `rtk cargo fmt --all -- --check`, `rtk cargo clippy --workspace --all-targets -- -D warnings`, `rtk cargo test --workspace` (178 tests), and the MSVC release build passed. The visuals after the change have not been verified because `orca status --json` reported the runtime as `stale_bootstrap`, unreachable, and `app.running: false`; neither Orca nor the owner's app was opened.

**A6/P0-04 · Settings transition artifacts.** The user reported artifacts after switching pages. The animation moved controls with `MoveWindow(..., false)`, then only invalidated the parent without erasing the background or scheduling a child paint; traces of the old positions could remain. `page_offset` now runs `RedrawWindow` with `RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN` after all controls have been moved. Passed: `rtk cargo fmt --all -- --check`, `rtk cargo clippy -p zenlid-settings --all-targets -- -D warnings`, `rtk cargo test -p zenlid-settings` (3 tests), and the MSVC release build. No screenshot after the fix is available yet: Orca showed only `Zenlid Preview`, not Settings; background input is not supported, so the animation was not triggered.

**A4/A5 · Oh My Pi model and idle status.** Fixtures show that the model ID is reported separately from the quota provider, invalid IDs are discarded, and a model change does not extend the working session. The non-minimal notch shows `Idle` on the right when there is no status or weather. Passed: `rtk proxy cargo fmt --all -- --check`, `rtk proxy cargo test -p zenlid-core claude::tests` (19 tests), `rtk proxy cargo test -p zenlid-app idle_date_fits_centered_clock_columns` (1 test), `rtk proxy cargo clippy -p zenlid-core -p zenlid-app --all-targets -- -D warnings`, and `rtk proxy cargo build --workspace --release --target x86_64-pc-windows-msvc`. The host profile was not changed. The extension and visuals have not been tested in a real OMP session.

**Research on notch setup across agents.** [Code Island](https://github.com/rifqiakrm/code-island) documents automatic hook installation on detected hosts, with backups and configuration preservation. [CrewTower](https://crewtower.app/agents) distinguishes events from hooks/plugins from process-only detection. [NotchAgents](https://github.com/sakshamsaini12/NotchAgents) documents installing the Claude hook from a menu and reading local data for other hosts. This is a comparison of documentation, not the result of running the apps. For Zenlid, the proposal is a single setup consent, without a button per agent; the `Detected` status must not trigger the working animation. This proposal has not yet changed the configuration or the product rules.

**A4/A6 · Automatic agent setup (K41).** Native Settings smoke test on an isolated Windows desktop and profile: declining consent writes no configuration; allowing it installs hooks on the Codex, Antigravity, and Oh My Pi fixtures; a rescan preserves hook contents and modification times; global removal turns consent off and preserves foreign Codex data. Claude was tested through editor and updater fixtures, not the real CLI. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, 52 targeted core/helper/Settings/app tests, an extension syntax check with Node, and `cargo build --workspace --release --target x86_64-pc-windows-msvc` passed (all through `rtk proxy`). Not yet tested in real agent sessions, including the Codex `/hooks` review and reloading the Oh My Pi extension.

**A5/A6 · Session model and Antigravity logo.** Fixtures prove that the Codex model comes from `model`, the Antigravity model from the parent's `modelName`, and the Claude model from the last assistant line in the parent log of the displayed session (without attributing the subagent model). The Oh My Pi extension uses `agent_start` and `message_start`, not `model_select` from upstream Pi; the Node fixture covers provider fallback and duplication. The minimal notch stays tight at rest, then makes room for a model when one is available. Settings draws a transparent raster from the Antigravity SVG to preserve the mask and gradient; the GDI+ test at 16 pixels covers the warm, green, and blue areas and the transparent edges. No testing was done against real agent profiles.

**A5 · Compact notch clock.** A screenshot showed the clock moving when `Show project names` was toggled. The 500 DIP notch now anchors the clock at 250 DIP; the left clip limits the label, music title, and timer before the clock area. The OMP `Done` detail keeps the model already received in the fixture in both project name modes. The fmt check, 24 dashboard tests, four renderer tests, the native notch smoke test, Clippy for `zenlid-app`, and the MSVC release build passed. The active Zenlid process uses the new build; the user's OMP session was not stopped.

**A2/A4 · Oh My Pi event path.** A temporary `CLAUDE_CONFIG_DIR` on the Zenlid process made the OMP helper and the listener choose different pipes. Codex, Antigravity, and Oh My Pi now use a pipe shared per user and Windows session, separate from the Claude pipe, which remains bound to the profile. The canonical Phase 0 test profile gets its own agent pipe. Windows fixtures prove that a difference in ordinary Claude profiles does not change the OMP address, Claude events are rejected on the agent pipe, and OMP events are accepted. 30 targeted tests, the fmt check, workspace Clippy, and the MSVC release build passed. The new build and helper were installed; the presence of an active listener was verified without sending events to the user's session.

### Regression evidence from synthetic fixtures · 30 December 2026

**B1 · Lyrics, OMP model and outline.** The fix shows seven lines with the same index for highlighting and clicking. If the player position is temporarily unavailable, the last line stays without a highlight or seek until sync recovers. Settings Music stores the three/seven-line choice; the notch buttons now say Earlier/Later and use 100 ms steps. The OMP end event sends the final model without the conversation payload; the dashboard shows a label when the model has not been reported yet. The outline uses fractional-pixel geometry, while the region and click bounds stay tied to the shape.

Passed: `rtk proxy cargo fmt --all -- --check`, `rtk proxy cargo clippy --workspace --all-targets -- -D warnings`, `rtk proxy cargo test --workspace` (63 app, 105 core, 18 hook, 4 Settings, 1 app startup, 2 hook startup), the OMP Node fixture, and the Windows x64 release build. A native test found region clipping at 77 DPI and then verified the fix. The proof uses synthetic fixtures. Lyrics for 10 songs and the visual appearance of Settings in the owner's session have not been tested. Old OMP instances need to be restarted to load the new extension version. M03 is still waiting for the owner.

**Installation update · 30 December 2026.** The second release build passed the tests, and its SHA-256 hash was verified during installation. The app, PID 20052, is running from the release path, and a notch screenshot was captured successfully. `assets/agents/oh my pi.svg` is now the source of the monogram shape; the icon inside the ring was enlarged. The extension file on disk was updated at 02:40:57, but all five visible OMP processes had already been running before that time. Those processes were not stopped. The owner must restart them once the sessions are safe, to load the model metadata change. Synthetic fixtures confirm that the model from `agent_end` also reaches the finished event without sending message contents.

**OMP icon color · 30 December 2026.** The Direct2D renderer in the notch and GDI+ in Settings now use the diagonal gradient from the original SVG: `#f84fcc` → `#9362f4` → `#00dbe4`. The Settings pixel test checks all three color ranges; `cargo fmt`, Clippy, the workspace tests, the synthetic OMP fixture, and the release build passed. The build is installed and Zenlid is running as PID 31476; a screenshot shows OMP active. The icon in the notch looks small in the screenshot, so color verification at a large size is available through the Settings pixel test. Backup of the previous binary: `target/installed-backup-20261230-030231`.
### Checklist waiting for the owner

- [ ] P0-02: record the numbers and reset times of the CLI and Claude Desktop side by side. The owner has already reported that they match on the real profile.
- [ ] P0-03: test the hook in Claude Desktop.
- [ ] P0-04, U02/U05 and W01–W03: `tools/Test-NotchClickThrough.ps1`, swap and unplug monitors, change DPI, test full screen, high contrast, and recovery after sleep.
- [x] A6: physically left-click and right-click the tray icon; Settings must appear in front and the menu must close on a click outside it. Reported fine by the owner.
- [ ] P0-05: 60/100 Hz monitors and visual assessment.
- [ ] P0-06 and A7: decide on a replacement for the one-hour B01–B03 runs, which will not be run according to [K23](KEPUTUSAN.md). The two old B01 runs used the binary from before the classifier fix.
- [ ] H04: permission notice from a real host to the first frame, and coexistence of the terminal and local Desktop.
- [ ] M03: turn lyrics on, play 10 songs, note which are out of sync or not found.
- [ ] M01–M02: source switching, latency, and controls in Spotify desktop, YouTube Music, and an app without metadata.
- [ ] A7: record 14 days of daily use without a crash. Builds and simulations do not replace real use. Use with the real account began on 29 December 2026, so the earliest completion is 12 January 2027.

**Defaults, auto-hide and agent label · 30 December 2026.** The default scale is 125%; display values already saved are still respected. Maximized apps and borderless fullscreen windows trigger auto-hide; the compact notch keeps the host name and shows the model as secondary text if there is enough room. Format, workspace Clippy, 195 tests, and the release build `target/verify` passed.

**CLI limit sources · 30 December 2026.** Claude CLI and OMP are separate sources: Claude is read through `claude auth status` and `claude -p /usage`; providers reported by OMP are read through `omp usage --json`. This diagnosis did not run a probe of the real account or read credentials. 

**Closing the fullscreen peek · 30 December 2026.** The fullscreen peek now runs the closing spring before the native window is hidden; the exit dwell remains 400 ms. Format, workspace Clippy, 63 app tests, 1 startup test, and the release build `target/verify-next` passed. A live screenshot has not been verified because the Orca runtime is not running.

**OMP, lyrics and fullscreen auto-hide · 30 December 2026.** A successful OMP response without a report now clears the host cache; a CLI failure still keeps the last reading. Settings Music has a default lyrics offset of ±5000 ms; negative moves lyrics earlier, positive delays them. The highlight of synced lines now fades/slides, while lyrics without timestamps are labeled unsynced. Auto-hide checks all visible windows on the monitor, not only the foreground. Format, Clippy, 65 app tests, 1 app startup test, 107 core, 18 hook, 2 hook startup, 5 Settings, and the release build `target/verify-final` passed. The build was opened, PID 18588. The output of the real OMP account was not probed, so the resolved empty cache does not yet prove that the CLI does not serve an old account report; a live Settings screenshot has not been verified because the Orca runtime is not running. 

**OMP · All account reports (synthetic fixtures) · 30 December 2026.** The parser keeps all valid reports per provider and gives them sequential `Report n` labels; identity metadata is not read. The quota overview shows all OMP reports, including when the same provider has a native source; the six-row limit was removed. Format, Clippy, 66 app tests, 1 app startup test, 107 core, 18 hook, 2 hook startup, 5 Settings, and the MSVC release build `target/verify-omp-all` passed. The real OMP was not run and the build was not opened, so that the real account was not touched; the active display of an OMP session has not been tested visually. 

**P0-04 · Peek and Music controls.** The hover reveal now retargets from the compact shape so that the spring is visible. The session notifications `Done`, `Permission`, and `Failed` bring up the idle-hidden notch for 3 seconds, then run the 400 ms close dwell and the closing spring; covered fullscreen is not broken through. The sound and Lyrics buttons are aligned with the transport; hovering over sound opens an animated volume slider, and drag and wheel set the volume. The fmt check, workspace Clippy, 68 app tests, 1 app startup, 107 core, 18 hook, 2 hook startup, 5 Settings, and the MSVC x64 release build passed. Synthetic fixtures only; native startup passed, a live visual check has not been done yet.
**P0-04 · Lyrics scrolling and preview.** Wheel scrolling now works on both synced lyrics and lyrics without timestamps; synced lyrics open around the active line, scrolling reaches the whole song, and a song change restores follow. `--music-preview` uses a synthetic track/lyrics without a runtime, listener, account, or network. The preview was at one point hidden by the default fullscreen rule; the preview now disables that suppression. Win32 reported the window as visible with bounds `669,0,1251,442`. Format, Clippy, 69 app tests, 1 app startup, 107 core, 18 hook, 2 hook startup, 5 Settings, and the MSVC x64 release build passed; a visual screenshot was not checked.
**RAM spot check of the synthetic preview.** `tasklist` recorded a `44,908 K` working set in one sample after the visibility update. The preview uses fixtures without a player, audio, or artwork; this is not a B01–B03/O01–O06 benchmark run.

**P0-04 · Music controls and notifications while hidden.** Volume is to the left of Shuffle, Lyrics to the right; the drag test checks that the slider stays visible when passing the 0% and 100% limits. Synced lyrics follow the active line again after 5 seconds without scrolling. Native tests distinguish maximized from borderless windows, check that a notification stays for 10 seconds and then closes with a spring, and reject automatic opening during fullscreen. Format, workspace Clippy, 202 workspace tests, and the MSVC x64 release build passed. Real games and players were not tested manually.

**P0-04 · Music hover height.** Music tests prove that the panel stays at 280 DIP without a banner when metadata is unavailable, a search is in progress, or the lyrics service is offline. The panel makes room for lines once lyrics are found. The closed notch size did not change; the offset setting remains in Settings → Music and its value is not shown in the notch. Format, workspace Clippy, 70 app tests, 1 native startup test, and 5 Settings tests passed. The running release was not replaced and Rustify was not tested directly.

**P0-04 · Inline volume slider.** The slider appears between the volume and Shuffle icons on the transport row, not as a popover above the button. The hitbox test checks clicks at both ends of the slider and its separation from the transport buttons. The drag test checks the 0% and 100% limits. Format, workspace Clippy, 71 app tests, native startup, and the MSVC x64 release build passed. The latest release was opened in Live mode. The slider's appearance has not been checked manually.

**A4 · OMP session identity.** The owner's screenshot from before the build was replaced shows an `Oh My Pi` session with status `Working` and the model filled in. The installed bridge matches the template for the release helper byte for byte. There were no changes to hooks, accounts, or models; live events after the build replacement have not been checked.

**A5 · View on the finished banner.** Clicking View acknowledges one `Finished` banner, fades it out, and opens the session in Agents without removing the `Done` result. The OMP fixture checks that the banner target is released immediately even while still hovered. A queue test confirms that the next finished notice and permission requests remain. Format, workspace Clippy, 206 workspace tests, and the MSVC x64 release build passed. The release was opened in Live mode; a click on a real OMP notification has not been checked.

**A5 · Agents that have exited.** The owner's screenshot shows Codex in the notch after its process was gone. Two paths could show it: the quota of the first agent when there is no session, and a session that does not send `SessionEnd`. The closed notch now shows only agents that have a session. Codex, Antigravity, and Oh My Pi sessions are released after their process has been seen and then disappears; Claude Code is excluded because its process name is not certain. The title of the quota panel without a session is now `Limits`. The model name appears only in the panel.

**M01 · Music when opened over a maximized window.** Startup sent the hidden status to the Music worker, so the worker slept and was not woken. Startup now sends the listening status. Format, workspace Clippy, 209 workspace tests, and the MSVC x64 release build passed. The release was opened in Live mode. The visual test of both fixes is not yet proven: the owner's screen is in full screen, so the notch is blocked, as the rules require.

**A3/A4 · Quota for all agents and three new adapters (K42).** The `Limits` button in Agents shows the quota of all connected agents while there is a session; tests check the button, scrolling of eleven rows, and the maximum panel height. The real OpenCode 1.19.6 and 2.7.0 and Pi 1.8.0 were run with a fake model server in a temporary folder. What was read from OpenCode: start, permission requested and answered, finished, cancelled, failed, deleted, and model. The OpenCode 2 test with two folders found events without a location; the plugin now checks the session owner, and both project names are correct. Pi: start, finished, failed, exit. Cursor has only been tested with sample payloads from the documentation. The `opencode-ai` installation on the owner's PC is broken: only an npm temporary folder remains, without an `opencode` command.

**A5 · Hover during games.** The hidden notch no longer opens while a game hides the cursor. A visible cursor at the middle of the top edge still opens it, following the owner's earlier direction. Not yet tested in a real game.

**A3 · One row per account in Limits.** OMP account quotas appear under their owner with the label `OMP account n`. The same account is not repeated if the weekly resets differ by at most 5 minutes and usage by at most 5 points. The owner's screenshot shows six rows becoming four. Scrolling beyond seven rows has only been tested with fixtures.

**P0-04 · The notch closes before hiding.** When an app starts to cover the screen, the notch stays for 1.2 seconds and then moves into the top edge. Closing because of idle and closing after hover use the same final motion. Tests check the delay, the inward motion, and reversal; a native test checks the closing sequence until it disappears. Format, workspace Clippy, 215 workspace tests, and the MSVC x64 release build passed. The release was opened in Live mode; the on-screen motion has not been seen directly and has not been tested in a game.

**A6 · Settings: transitions, tabs, sounds and background.** The owner's screenshot shows the description background extending outside the card in Agents and Music. The cards were fixed, and a test now checks all controls on every page against the card edges. The old page transition moved every control one by one; now a single image of the page moves. Tabs are ordered by dragging or with Alt+Up/Alt+Down. The release build ran on a separate Windows desktop with a temporary profile: six pages were captured, dragging changed the order without changing the switches, clicking still changed the switches, and the volume and order were saved. A 12-second MP3 and a Windows WAV opened and finished playing at volume 0 through the same player commands; the actual sound has not been heard.

**M01 · Lyrics while loading.** The text `Looking on LRCLIB.net…` was replaced with a spinning ring and `Loading…`. Not yet seen directly.

**A5 · Small letters in the notch.** At Size 100%, 11 DIP text appears at about 9 px but used the letterforms for 11 px. The optical size now follows the actual size; the letters are about 3% wider and more open. Format, workspace Clippy, 217 workspace tests, and the MSVC x64 release build passed.

**A2/A3/A6 · Notch, sounds, Settings, font and logo (K44, K45).** The ring now disappears when the agent stops; the limit is attached to the agent name; weather appears on the right side and can be selected in Settings › Display; the notch reappears from the top edge. Why the alert volume changed only after release: the volume was sent once at the start of playback, and a new sound was rejected while the old one was running. Music volume previously stopped working if one app had more than one audio stream, and every step rescanned all streams. Now all of that app's streams are set directly. This has not been tried with a real browser or player.

The notch was rendered to images by the real renderer with made-up data: seven closed layouts at 77 and 192 dpi, plus the Agents, Music, Timer, and empty panels. The release build of Settings ran on a separate Windows desktop with a temporary profile: switches and text save by themselves, a size of 900 is rejected with an explanation, notch changes made at the same time are kept, and closing immediately saves the last value. The volume command on a file being played changes its value. The on-screen appear animation, the new sounds, and the tray appearance have not been seen or heard.

CI on `c1ba941` is red because Windows limits the size of the test window on a single small screen. The test now gets past that limit; its result in CI is not yet proven. Format, workspace Clippy, 221 workspace tests, and the MSVC x64 release build passed. The notch exe grew from 1.67 to 2.07 MB because of the font.

**A2 · Larger notch, weather and logo.** The owner's screenshot shows the weather disappearing when two agents are running; that rule was removed and weather has a fixed place on the right. The closed notch became 600 × 38, agent icons went from 11.5 to 14.5, and the owner's Size was raised from 100% to 125%. The logo was replaced with a face with a notch and closed eyes because the first version resembled a power button. A native render with made-up data checked six layouts; the appearance on the owner's screen has not been seen.

**M01 · Volume inside the player (K46).** The owner's screenshot shows the notch at 100% while Rustify is at about 20%: the notch only set the Windows volume. Rustify exposes a `Volume` slider through Windows accessibility. The real media worker ran against Rustify while it was playing a song: the notch read 11.4%, went up to 14.4%, the slider in Rustify read 14.4%, and it was then restored. Spotify desktop and Apple Music have not been tried.

**A3 · Refresh in Limits.** The owner logged out of one Claude account in OMP and its row stayed visible. Account readings are kept in memory until the next scheduled read: 5 minutes while an agent is working, 30 minutes at rest. The Limits header now has a refresh button with a ring while waiting, for at most 2 minutes. The OMP documentation says `omp usage` only reports accounts that are still logged in; that command was not run separately to check this, and the owner confirmed that the row disappeared after this build was opened. If `omp usage` fails, the old reading stays visible.

**A2 · Notch width follows its content.** The owner's screenshot shows empty space beside a short title because the closed width was fixed at 600. The width is now measured from the visible text. A native render checked titles that were short, medium, and too long, and layouts without a clock, without agents, and with six agents. The width change when the song changes has not been seen directly.

**A2/A6 · Tight notch, mascot and clock styles (K47–K49).** The owner judged the notch still too wide on both sides. Previously the short side was made as wide as the long side to keep the clock in the center. Now each side is only as wide as its content: with sample data, music + agent + weather becomes 468 DIP, date + clock + weather 268, date + clock + `Idle` 244. A native render checked six layouts, five clock styles, the pill, and Minimal notch at 96 and 192 dpi. The release app ran on a separate Windows desktop with an idle delay of 1 minute: the shape changed to 128 × 58, stayed for about 1.6 seconds, then moved into the top edge and disappeared. The same test showed the notch widening to 600 for a moment at startup; its initial size is now 264. The mascot over a full-screen game or video has not been seen directly.

**A3 · Token usage could not be opened.** The Claude Code row in Limits was clickable only when there was no session at all, so a session of any agent disabled it. The row now always opens today's tokens, 7-day tokens, and both limits, and today's total also appears in the row. Clicking a session in the list opens its detail directly, and the detail no longer moves to another session when a new event arrives. Tokens remain for Claude Code only because other agents do not report them.

**A5 · Animated Weather and System (K50).** Seven sky conditions were rendered: clear, night, cloudy, rain, storm, snow, and fog. At 120 dpi one frame takes 2.7–3.8 ms of CPU for rain and 3.8 ms for System, or about 8–11% and 6% of one core while its page is open. The System graph line is drawn as a single path; previously 4.9 ms. The network counter uses the busiest adapter and has not been compared with Task Manager.

**A6 · Settings animation.** `AnimateWindow` was used on a composited window without a title bar, and the owner saw no motion at all. Its replacement was measured from outside the process: opacity rises 0 → 255 and the position rises 22 px in about 260 ms on opening, then 255 → 0 in 140 ms on closing.

**R1 · Installer and updates (K51, K52).** `Zenlid-Setup.exe` was tested on a separate desktop with a temporary profile folder: install, run, OMP hook installed for that copy, update while the app is running (the old process ends, a new process appears), then uninstall. After uninstalling, no program files, hooks, shortcuts, startup entries, or app list entries remained, and the settings were kept. The update follows the GitHub redirect with a public 579 KB download: a correct hash is accepted, a wrong hash is rejected and its file is deleted. **Check for updates** contacts GitHub and reports the latest version. Not yet tested: other PCs, an update from a real Zenlid release because none exists yet, and SmartScreen. The exe is not signed.

**A6 · Accent color and Settings messages.** The owner asked what the accent color is for. A side-by-side render showed that the 70% limit warning and `Needs you` also used the accent, so with green their color was the same as a safe limit. Warnings now stay orange, and Settings also uses the accent. The texts `Saved.` and `Changes save automatically.` were removed; a message appears only when there is something to know. All 22 options in Appearance were clicked in the release Settings with a temporary profile, and all of them were saved. Format, Clippy, 231 tests, and the release build passed.

**A6 · Settings pages, size and frame rate (K60).** Pages used to move with a window timer, which gives about 64 frames per second on a 165 Hz display. They now move in the compositor, and the cover for that was present on every change of page. The change itself takes 40–150 ms on a hidden desktop. Size, distance, frames per second, power saving, theme, glass tint, prayer method, reminder and the parts of System were clicked in the release Settings with a temporary profile, and every value reached the file. The version of Claude Code stays visible after Settings is closed and opened again.

**A5 · Frame cost (K60).** The owner saw the rings on System stutter. The page drew 15 times per second through a message timeout, which is only as exact as the system timer. It now uses the frame timer at up to 60. At 96 dpi one frame costs 4.9 ms of CPU for System, 3.9 for Weather and 1.9–2.4 for the other pages, all in a release build. System therefore takes about 30% of one core while it is open, or 2.5% of a processor with 12 threads. With the notch hidden, the new and the previous build both stay below 2% of one core in two alternating runs of eight seconds each.

**A5 · Temperature (K61).** The GPU temperature from the Windows graphics kernel was 42.9 °C on the RTX 3050 while `nvidia-smi` showed 43. The Ryzen 5 5500 of the owner reports no temperature to Windows, so none is shown. The reader for HWiNFO was only tested with a synthetic table.

**A2 · Tokens of Codex and Antigravity (K59).** Codex 0.180 answered with limits and tokens in about one second. The sums for Antigravity equal an independent calculation over three windows in the real databases. Codex does not say in which time zone its day starts, so today can stay empty for the first hours of a local day. Reading while Antigravity writes was only tested with a synthetic writer.

**A5 · Prayer times (K55).** Compared with published tables: Jakarta, Surabaya, Medan, Makassar and Jayapura on 92 to 365 days each, within 1 minute of Kemenag; Makkah on 334 days outside Ramadan, within 1 minute; Singapore on 365 days and Houston on 62, within 2 minutes. Isha in Makkah is 30 minutes early in Ramadan, and the correction for places above 250 m is missing. An announcement comes once and is dropped five minutes after its time. The city search found Bandung in West Java first and in East Java with the next click. A real adhan file and the sound over a real full-screen game are still untested.

**A6 · Themes and Glass (K56).** All themes were rendered on System, Prayer times and Music, and Light also on Weather, Timer, Agents and the closed notch. The logo of Codex was white on white in Light and now follows the theme. Glass was captured over a striped test window: blur, corners and shoulders are correct, and a still notch presents no frames. In a fast motion the blur can be one frame late at the moving edge, at most 14 px. Low darkness over a white window makes gray text hard to read.

**A6 · Mascot and logos (K57, K58).** All 13 moods were rendered in two sizes. A first version let the mascot hang below the notch during a banner. The owner found that odd, so it now stands inside the banner. Banners for Claude Code, Codex, Antigravity and Oh My Pi were rendered from their own hook events and show their own logo. Format, Clippy, 253 tests, and the release build passed.

**A5 · Prayer page and method (K55, K62).** The page was rendered at eight moments of one day in Cibinong, from before Fajr to late night, and once in Light. One frame costs 2.6 ms of CPU at 96 dpi in a release build, so about 16% of one core at 60 frames per second. The method was checked for 34 places, including both sides of the Strait of Malacca and of the border across Borneo. The borders are rough lines, so a place right at one can get the method of its neighbor. JAKIM has not been compared with a published table.

**A4 · Volume of a minimized player (K63).** The owner saw the volume jump back while the player was minimized. Rustify accepted 0.57 through Windows accessibility and still reported 0.60 after 1.5 seconds. A first fix let only Windows change the volume and handed the level to the player once it was opened. The owner found that raising it did nothing, and that the music got loud on opening, so that was replaced. Zenlid now opens the minimized window for a moment with full transparency. In Rustify the slider moved after 52–137 ms, the window was minimized again with its old style, and the foreground window stayed the same. A test through the whole media worker kept the shown level, and the volume in Windows was back at 100% afterwards. Accessibility used to move the keyboard to the player with every change of the volume; that is turned off. Spotify and Apple Music are not installed on this PC and stay untested.

**A6 · City for the prayer times.** The button `Next match` was not clear to the owner. Up to three cities now appear below the field and can be clicked, as on the Weather page. The second result for Penang was chosen in the release Settings and reached the file.

**A3 · Hover during a notice.** The owner could not open the notch by hovering while a notice was shown, because only the plain closed notch reacted. With a permission request that lasted until it was answered. A notice now opens the panel after the same 200 ms, also when it came out of a hidden notch or appeared below a resting pointer that then moves. The notice stays at the top of the panel. The smoke test covers the delay. The two cases with a hidden notch and a resting pointer were not driven with a real pointer.

**A6 · Tour for new users (K64).** Tested in the release build on a separate desktop with an empty profile. The notch opened with the tour by itself, six clicks led to its end, and `tour.json` was written. The next start did not show it. **Take tour** in Settings opened it again, and **Skip** closed it. Settings started with `setup` opened Agent setup. All six stops were rendered, one of them in Light. Not tested: the tour over a real maximized window, and a fresh installation on another PC.

**A5 · To-do page (K65).** Rendered in eight states, in Black and Light. Typing was tested in a running notch on a separate desktop: text with an accent, an emoji, Backspace and Enter reached `todo.json`, a click finished a task, and keys after Esc were ignored. That desktop has no foreground window, so this one test build skipped the check that the notch got the keyboard. Taking the keyboard and giving it back in daily use still has to be confirmed by the owner. One frame costs 1.9 ms of CPU.

**A6 · Defaults, reset and tour (K66, K67).** An empty profile started with Agents, Music, Timer and System only. **Reset** put the size back from 145 to 125 and the distance from 40 to 0. The tour was rendered at 15 moments, and one frame costs 3.0 ms of CPU. Format, Clippy, 260 tests, and the release build passed.

**A6 · Theme change and Glass (K68).** On Glass the eyes and the notch of the mascot became white washes, so its face was gone. Colors of pictures now stay as they are, checked in renders of the six tour stops and three pages on Glass. The blend of two themes was rendered at four moments. In a running Settings window, the cover of the circle appeared with each click and was gone after 0.75 seconds. The motion itself was not seen on a display. Between a dark theme and Light, text is hard to read for a few hundredths of a second.

**A6 · Reset left an old piece of the slider.** The owner saw it after **Reset**. Windows only repaints its own small thumb when the value changes in code or with the arrow keys. In the window itself, 59 to 91 of 218 columns were stale before the fix, and 0 after it.

**A6 · Beta 2 stalled Settings pages with a slider.** The first fix for the stale slider asked for a new paint inside every paint. Display, Appearance and Alerts then painted without end, which took 0.87 seconds of CPU per second and kept page changes from finishing. The owner recorded it. The slider now asks once, after its value changes. Ten page changes, including all pages with a slider, used no measurable CPU at rest, and the slider still has no stale columns after **Reset** or an arrow key. Format, Clippy, 260 tests and the release build passed.

**A5 · Fasting and the Hijri date (K70).** The first version only looked for the moon from Aceh and measured Malaysia like Indonesia. A check against published sources on 31 December 2026 found both mistakes: 1 Rajab 1448 was a day late for Indonesia, and 1 Muharram and 1 Shaban 1448 a day early for Malaysia.

Now the date matches all 29 checked month starts of Indonesia (decisions of the ministry from 2022 to 2026, its calendar for 2027, and public holidays from 2024 to 2026) and all 27 of Malaysia (its calendar from January 2026 to December 2027, and two months of 2025). Against the Umm al-Qura calendar of .NET, 551 of 552 months from 1425 to 1470 start on the same day. The position of the moon matches [BMKG](https://www.bmkg.go.id/tanda-waktu/hilal-gerhana) and MUIS within 0.06 degrees.

| Rule | Source |
| --- | --- |
| Indonesia: 3 degrees high from the ground, 6.4 degrees from the sun from the center of the earth | [Regulation 1 of 2026](https://peraturan.bpk.go.id/Download/409326/permenag-no-1-tahun-2026.pdf) |
| Malaysia, Singapore, Brunei: both from the ground | [MUIS, February 2025](https://www.muis.gov.sg/resources/media-releases/announcement-by-mufti-beginning-of-ramadan-2025-muslims-in-singapore), [IBTimes](https://ibtimes.id/neo-visibilitas-hilal-mabims-dan-awal-ramadan-1446-h) |
| Elsewhere: Umm al-Qura since 1423 AH | [R.H. van Gent](https://webspace.science.uu.nl/~gent0113/islam/ummalqura_rules.htm) |
| Imsak 10 minutes before Fajr | [Kemenag](https://kemenag.go.id/nasional/penjelasan-kemenag-waktu-imsak-10-menit-sebelum-subuh-3u18r0), [MUIS](https://ask.gov.sg/muis/questions/cm7x3q4s000q1y5wzcvtaiohq) |
| No fast on both feasts and on 11 to 13 Dhul-Hijjah | [NU Online](https://islam.nu.or.id/syariah/5-hari-yang-diharamkan-berpuasa-mV3KO) |
| Isha in Makkah 120 minutes after Maghrib, by the date of the day | [FirdawsWay, with data of KACST](https://firdawsway.app/ar/guides/umm-al-qura-ramadan-isha) |

Open: NU started Rajab 1448 a day after the ministry, and Muhammadiyah expects Eid 1448 a day before it. No calculation can follow both, so people move the date by a day. Pakistan, India and Turkey have rules of their own, for which Umm al-Qura is only close. The page was rendered in nine states, and all choices in Settings › Fasting were saved. No real imsak or iftar was heard yet.

**A6 · Menu of a right click (K72).** Rendered in twelve states on five themes. In a running notch on a separate desktop, in Black and Glass, it appeared 37 to 41 ms after the click, and Esc closed it in 0.16 seconds. Arrow keys with Enter, a first letter, and a click on Quit did what they should. That desktop has no foreground window, so taking the keyboard, giving it back, and closing on a click elsewhere were left to the owner, who used the menu on his display and approved it. Format, Clippy, 273 tests and the release build passed.

**A7 · Warning at the first start.** Microsoft Defender 4.18.26110.10 scanned the installer, the ZIP and the three programs of beta 4 on 31 December 2026 and found no threats. What people see is SmartScreen, which [warns about every unsigned file](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) and starts again with each version. A signature lets that trust carry over, but does not remove the warning at once. For this project, [SignPath Foundation](https://signpath.org/terms.html) is free but asks for a known project; Azure Artifact Signing is not open to individuals in Indonesia. Other antivirus programs were not tried.

**A6 · Tour, menu and memory after beta 4.** The owner reported that the tour crashed on **Connect agents**, **Choose pages** and **Choose a look**, that the menu of a right click was slow, and that Zenlid used 35 MB. The crash was a second borrow of the dashboard while the first was still open. On a separate desktop the three buttons now open Settings and Zenlid keeps running.

Every menu used to create a graphics device, fonts and icons of its own. They now belong to the notch and the menu shares them:

| RTX 3050, 165 Hz, release build | Before | After |
| --- | --- | --- |
| Preparing the menu | 105 to 127 ms, 364 ms the first time | 2 to 10 ms |
| Memory left behind by each menu | 2 to 3 MB | About 0.1 MB, and it levels off |
| Private working set of a renderer on its own | 18.5 to 18.8 MB | 14.8 MB |

The last row comes from a driver flag that leaves out worker threads. The running program used 18.9 MB at rest and 21.3 MB after 12 menus, with an isolated profile and without agents. The owner's beta 4 used 28.5 to 33.7 MB with his agents, so the two are not the same load. At rest and closed it took 16 ms of processor time in 10 seconds. About 9 MB belong to Direct3D and its NVIDIA driver alone. Releasing caches with `Trim` gave back 0.2 MB, so it was left out. The notch also moves on while a menu is open: its outline went from closed to the panel in 0.3 seconds. The owner still has to judge the menu on his display.

**R1 · Folder of the installer (K74).** With a temporary registry and profile on a separate desktop, Zenlid was installed into a chosen folder and updated there, with its shortcut and startup entry. Cancelling the folder dialog leads back to the question. Removing it left no program file, shortcut, startup entry or list entry, and kept the settings and a foreign file in the same folder, since it now only deletes files with names that the installer writes. Microsoft Defender found no threats in the installer, the ZIP and the programs of beta 5.

**A2 · Questions in Settings (K75).** On a separate desktop with made-up agent folders, all three questions were opened in Black and Light. Esc and **Not now** changed no file, Enter on **Connect** installed the hooks, and Enter on a question that removes or loses something kept everything. A click beside the panel does nothing. The white marks of Codex, OpenCode, Cursor and Pi could not be seen in Light, also on the page itself; they are dark there now. The box for screen readers was not opened.
