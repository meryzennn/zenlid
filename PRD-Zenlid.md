# Zenlid · PRD and implementation specification

**Draft 1.6 · Windows 11 x64 · v0.1 development active · Phase 0 validation continues**

Zenlid is a notch for monitoring several coding agents while still seeing the media that is playing. Music sits on the left. Active session cards take turns on the right. When a session needs a decision, Zenlid puts it first without switching apps.

**Example flow.** The Spotify cover appears on the left when available. Codex CLI, Claude Code and Antigravity run at the same time. Every four seconds the front card moves back and the next card moves forward over 320 ms. Claude asks for permission. The rotation stops and `Claude · Needs you` appears. The user answers in Claude. Once its status is confirmed, the queue runs again. The durations are proposals for testing.

**Changes since 1.4.** The Claude tab has grown into Agents. Codex research was brought forward, Antigravity was added and features were separated per host. Album art comes from Windows when available. Synced lyrics are designed for sources that allow them. Spotify integration with third-party lyrics remains on hold.

**Research map.** Read the [agent comparison](docs/RISET-AGEN.md), [card motion](docs/ANIMASI-KARTU.md) and [music and lyrics](docs/MUSIK-DAN-LIRIK.md). **[TEST]** requires measurement. **[PROPOSAL]** is waiting for a product decision. Only the [findings](docs/temuan.md) state actual results. Implementation instructions apply once the development phase is separately authorized.

## Summary of 1.6 decisions

Open the [design guide](DESIGN.md), [12 vector screens](design/Zenlid-UI-v1.6.svg) and [offline prototype](design/Zenlid-Prototype-v1.6.html). The animations and all data in the preview are synthetic. Version 1.6 is a document revision. The first planned app release is still v0.1.

| Priority | Core value | Acceptance conditions |
| --- | --- | --- |
| Validation | Know when agents are working and need checking, without losing focus | Tests of local hosts, notice latency, click-through, DPI changes, smoothness and baseline RAM |
| v0.1 | One place for sessions, available quotas and media | The right card, separate data sources, no stale cover. Permissions are answered in the source app |
| v0.5 | Licensed local lyrics, focus, file shelf and system | Media source and timing match, controls fit the host's capabilities, background cost is measured |
| v1.0 | Advanced features and distribution | Per-device tests, clean update and uninstall, privacy and license review |

The [analysis of WacOS and Claude Desktop](docs/WACOS-CLAUDE.md) explains the limits of local status, token logs and account meters. The highest optimization target is **≤ 15 MB at idle**, with additional processes counted. The initial pass threshold is kept separately in section 9. There are no benchmark claims for Zenlid or Nusa.

## 0. How to use this document

It applies to human contributors, Claude Code, and Codex. The working guide is in [AGENTS.md](AGENTS.md).

1. Work phase by phase (section 13). The owner approved the development of A1–A7 alongside Phase 0 validation (K21). Before a release or development of the next phase, prove the exit conditions and wait for the owner's approval.
2. Start with Phase 0 to prove the main assumptions. If the results differ from the assumptions here, report that first before changing direction.
3. Write everything from scratch. Do not copy code, assets, or icons from WacOS, Nusa, Nutch, or other notch apps.
4. Items marked **[TEST]** are not yet proven. Prove them on a real machine and record the results in `docs/temuan.md`.
5. Do not add dependencies, features, or files beyond what was requested without asking.
6. Do not enable integrations or change the real profile of any agent for research. Do not change the real `~/.claude/settings.json` during development. Use a test folder through `CLAUDE_CONFIG_DIR`.
7. Interface text is in English. Code comments and identifier names are also in English.

---

## 1. Product

### Problem

Users who run several agents lose track of which work is still running, waiting for a decision, or approaching an account limit. Switching windows to check status breaks their focus.

### Users

Windows developers who use one or more coding agents in a terminal, desktop app or IDE, often while listening to music.

### Goals for version 1.0

| Goal | Measure of success |
| --- | --- |
| Usage is readable at a glance | Window and percentage used match the card's source. Use a remaining label if the unit is an amount left |
| Reset time is clear | Countdown and reset time for the 5-hour and weekly limits |
| Parallel sessions are readable | Three active sessions take turns without shifting the music. The oldest request immediately goes first |
| Accurate cover and lyrics | No cover from the previous song after the new result is confirmed. Sync only for legitimate sources with a valid timeline |
| Fast permission notifications | While the notch is visible, the notice appears < 1 second after the helper receives each supported `PermissionRequest`. Measure the delay from the host dialog separately |
| Lightweight | Idle optimization target of ≤ 15 MB and CPU < 0.1% for the total added. Initial pass limit for the main process of < 30 MB and < 0.5% |
| Safe to install | No admin rights, no reading of login tokens, can be removed cleanly |

### Out of scope

- Replacements for the Windows shell such as a menu bar, Dock, or Finder.
- Accounts, own servers, telemetry.
- macOS and Linux.
- AI chat inside the notch.

---

## 2. Design decisions and initial hypotheses

| Item | Decision |
| --- | --- |
| Name | Zenlid. Written `zenlid` for the repo, program, and crate |
| Code origin | From scratch, no fork |
| Language and stack | Rust, `windows` crate, Direct2D, DirectWrite, DirectComposition |
| System | Windows 11 64-bit, per-user install |
| Primary Claude limit source | The main candidate [TEST] is the structured report from `/usage` through the user's own official CLI |
| Backup Claude limit source | Status line, only if the user turns it on |
| Session status | Per-host adapters for official hooks or supported events, feeding a local named pipe |
| Credentials of all providers | Never read, stored, or sent |
| Closed notch | Media and cover on the left, agent cards on the right. The two parts move independently |
| Settings | Separate program, `zenlid-settings.exe` |
| Renderer evaluation | Test Direct2D software and UpdateLayeredWindow if the target is missed. Keep the native Rust overlay without WebView |

---

## 3. Agent and environment support

**One card per parent session.** The identity of the agent app is separate from the model. Merge two views only if there is evidence of the same session and context. Subagents live inside the parent card. A failure to read the quota does not hide the session status.

| Research priority | Activity signal | Quota data |
| --- | --- | --- |
| Claude Code CLI and local Desktop | Hooks and Desktop compatibility tests | Conditional `/usage` or optional status line |
| Codex CLI and local Desktop | Hooks reviewed by the user. Test per build | App Server `account/rateLimits/read`, windows follow the source |
| Antigravity App, CLI and IDE | Native hooks, including `Stop.fullyIdle` | `agy usage --json` on supported accounts, per model group |
| Gemini CLI and GitHub Copilot CLI | Expansion candidates through official events | Status only until a suitable source exists |
| Other agents | Test support for portable hooks or official interfaces | Do not estimate quota from activity |

All rows are research targets. Show only the capabilities that are actually ready for that host. Without trusted events, use `Not connected`. Do not assume that web, WSL, SSH or cloud sessions are automatically visible.

### 3.1 Claude details per environment

Separate **account quota** from **local activity**. Quota numbers come from the active account of the data source. They do not prove that a particular session consumed that quota.

| Environment | Quota that can be shown | Session status | Local tokens |
| --- | --- | --- | --- |
| Windows terminal | Eligible CLI report or active status line | Hooks [TEST] | JSONL [TEST] |
| Desktop, local Code | CLI report if the account and plan match [TEST] | Desktop hooks [TEST] | If the format and folder match [TEST] |
| Desktop, regular chat | Only account numbers from available sources | No | No |
| Cloud or SSH | Only account numbers from available sources | Out of scope | Out of scope |
| WSL2 | Does not assume the same account | Not yet decided | Not yet decided |

Desktop and CLI are tested separately, then together. Verify the runtime version, active configuration directory and account match manually without recording identities. Do not infer the session origin from the working folder. If the origin is unclear, use `unknown`.

If the CLI is not available, local session status may still be shown when hooks are proven to work. Show `5h --` and `Install Claude Code CLI to see limits` with the [official instructions](https://code.claude.com/docs/en/setup). Do not install components automatically.

## 4. Appearance and behavior

The tables use DIP on the design grid. The live view at the 100% size setting uses 80% of this grid. The default size of 125% shows the full grid. Windows scaling is still applied separately.

### 4.1 Shape

| State | Width | Height | Bottom corner radius |
| --- | --- | --- | --- |
| Hidden | 0 | 0 | 0 |
| Closed | Follows the content on both sides, about 264 at idle and at most 600 wide ([K47](docs/KEPUTUSAN.md)) | 38 | 16 |
| Closed, **Minimal notch** | 140 when there is no music or timer | 34 | 14 |
| Notice | 480 | 72, or more if the command is long | 22 |
| Open | 540 | Follows the content, 420 maximum | 22 |

- `notch` style: attached to the top edge of the screen. Both top corners curve outward 10 DIP to the screen edge. This is the default.
- `pill` style: sits 6 DIP below the top edge, with all corners rounded.
- Positioned at the top center of the selected monitor. The distance from the top can be set from 0 to 120.
- The area outside the shape must let clicks through to the window below it.
- The window never takes focus, is not in the taskbar, and is not in Alt+Tab.

### 4.2 State transitions

| From | To | Trigger |
| --- | --- | --- |
| Closed | Grows slightly | The cursor touches the notch. Returns to normal if the cursor leaves |
| Closed | Open | The cursor stays over the notch for 200 ms, or a click |
| Open | Closed | The cursor is outside for 400 ms, a click outside [TEST], or Esc if there is a local input context [TEST] |
| Closed | Notice | There is a new notice |
| Notice | Closed | 10 seconds without the cursor over it. A permission notice keeps waiting for an answer even if the notch hides again |
| Notice | Open | Click the body of the notice. `View` closes the finished banner while opening the session in Agents; the `Done` result stays recorded |
| Any | Hidden | An app is maximized or full screen on the same monitor and the setting is on. The notch stays briefly, the mascot falls asleep, then the notch closes to the top edge before disappearing (K48) |
| Hidden | Temporary notice | A notice opens the notch for 10 seconds when idle or when an app is maximized, but not during full screen or a borderless game |
| Closed | Hidden | No music is playing, there are no active sessions, requests or notices, and the notch is not touched for the chosen idle time |
| Hidden | Temporarily open | The cursor is at the center of the top edge of the primary monitor for 200 ms |
| Temporarily open | Hidden | The cursor is outside the panel and the top center zone for 400 ms, while the reason for hiding still applies |
| Hidden due to idle | State that matches the activity | Music plays, a session works, or a request or notice arrives |
| Hidden | Previous state | The app is no longer maximized or full screen |

The reveal does not take focus or capture input while hidden. The overlay may not be visible in exclusive full screen. Do not capture Esc globally. If a passive window does not receive that input, keep a way to close with the pointer. Detailed behavior is in the [UX specification](docs/UX.md).

A new notice does not close a panel that is open. Its content enters as a row at the top of the panel.

### 4.3 Closed notch content

| State | Left | Right |
| --- | --- | --- |
| Music and one session | 22 DIP cover, indicator and title | Agent name, status or valid meter |
| Music and several sessions | Content stays fixed during rotation | Front card, two back edges and position `1/3` |
| No sound | Active timer, project alias if chosen, then clock | Active agent with duration |
| No work | Music, timer or clock | Valid summary of the chosen provider or `Idle` |
| Session waiting | Left content stays | `Needs you` and the source name. Rotation stops |
| Quota unknown | As before | Status and duration without made-up numbers |

- The clock ends the left side, after the music, timer or project. Without those, the date and time appear together. **Date & time** in Settings turns it off.
- The percentage comes first, then a divider and its window: `62% | 5h` means 62% used. Distinguish remaining amounts such as `12 left` from percentages. Do not combine the quotas of several services.
- Truncate long titles with an ellipsis. When space is tight, keep the agent name and important states. A left click on the media zone opens Music. A click on the card zone opens Agents. The secondary button opens Settings, Pause for 1 hour or Quit.
- [PROPOSAL] Automatic rotation only for two or more active sessions. A reading delay of 4 seconds after the movement finishes, and a 320 ms transition. Hover, pin, an open panel and attention requests stop the rotation. If Windows animations are off, use manual selection. The [motion specification](docs/ANIMASI-KARTU.md) governs direction, layer order and interruptions.

### 4.4 Open panel

**The same frame for all pages**

| Part | Content |
| --- | --- |
| Header left | Page title |
| Header center | Zenlid ring, date, and time, for example `Sat 26 Dec` `10:24` |
| Header right | Equalizer if there is sound. A click opens the Music page |
| Middle | Page content |
| Bottom | Row of tabs, a divider, then the gear icon |

- Tab order: Agents, Music, Timer, Shelf, Tasks, System. It can be changed in settings. Pages whose feature is off are not shown.
- The active tab has a `surface` background and its own color: Agents `#FF9F45`, Music `#FF6B8A`, Timer `#9B7BFF`, Shelf `#FFC24B`, Tasks `#5FD38A`, System `#4FD1C5`.
- Change pages by clicking a tab, using the mouse wheel over the panel, or using the arrow buttons on the left and right sides. The change slides over 200 ms.
- The panel opens on the last page used, unless it is opened from the Agents side or the sound side.
- The 12-hour or 24-hour clock format follows the Windows setting.

**Agents page**

The header shows the number of sessions and a `Limits` button, which opens the 5-hour and weekly quotas of all connected agents, including those not running. Connected agents without numbers are still shown with their explanation. Accounts reported by Oh My Pi appear under the owner of their quota as `OMP account n`, and are not repeated when the original agent already shows the same account: weekly resets at most 5 minutes apart and usage at most 5 points apart. More than seven rows scroll. The selected card contains the app, the host if known, the project alias, status and time. A stable list provides selection and pinning. Hide unsupported statistics. Codex uses its respective buckets. Antigravity distinguishes model groups and remaining values. While Music is open, show notices without changing the page.

**Details for the Claude Code card**

1. Session row: `<session name> · <folder>` on the left, and `Working · 4m 00s`, `Needs you`, `Done`, or `Idle` on the right.
2. Four columns summarizing the session and usage

| Column | Large line | Small line | Accent line |
| --- | --- | --- | --- |
| This session | `4M tok` | `≈ $8.76` | |
| 5-hour limit | `62% used` | `405M · ≈$360` | `resets 1h 35m` |
| Weekly limit | `41% used` | `Tue 07:00` | `resets 2d 21h` |
| Today | `1.0B tok` | `≈ $930` | |

3. Other sessions: one row per session, 5 maximum, shown if there is more than one. Each contains the name, folder, and status.
4. Footer: `Updated 2 min ago`, and `API-price estimate, not your bill` if the cost is shown.

Hover over the token number to see its breakdown: input, output, cache write, cache read.

Weekly limits per model, if present in the report, appear as extra rows below the columns.

The content of the Music, Timer, Shelf, and System pages is described in section 6.

### 4.5 Notices

| Notice | Content | Sound | How often |
| --- | --- | --- | --- |
| Needs permission | `Needs permission · <folder>` and the tool name. An optional safe summary, if available | Yes | Once per distinguishable request |
| Done | `Done · <folder>` and the work duration | Yes | Only if the work took more than 30 seconds |
| Failed | `Stopped · <folder>` and the error type | Yes | Every event |
| Limit threshold | `5-hour limit at 90%` and the reset time | Yes | Once per threshold per window |
| Limit restored | `5-hour limit reset` | Yes | Once per reset, only if it was previously above the first threshold |

The `5-hour` example labels are only for the five-hour window. Use the actual duration on other meters. Replace the folder with the session alias if the project name is hidden. The default thresholds are 70% and 90%. A jump from 65% to 94% triggers one notice for the highest, and both are considered passed. There is no reset notice before there is a new valid observation.

Use `Review in Codex` or `Review in Claude` according to the verified source. For other hosts use `Check host` if relevant. Direct decisions are specific to the Claude v0.5 design. For Claude, only `PermissionRequest` is the basis for the < 1 second target. `Notification.permission_prompt` can be about 6 seconds late. Classify it as a backup and merge it with a notice still waiting from the same session.

### 4.6 Colors, fonts, and icons

| Token | Value |
| --- | --- |
| `bg` | `#000000` |
| `surface` | `#2B2B2B` |
| `text` | `#FFFFFF` |
| `text-dim` | `#A3A3A3` |
| `accent` | `#FF9F45` |
| `good` | `#5FD38A` |
| `critical` | `#FF5A4F` |

- Limits: below 70% white, 70 to 89% `accent`, 90% and above `critical`. They always come with a number, so they do not depend on color alone.
- Geist for text, JetBrains Mono for clock, percentages and durations so the numbers do not wobble. Sizes 12, 13, 16.
- Zenlid ring: a gray circle with an `accent` arc of a quarter turn and a dot in the center.

### 4.7 Animation

- Shapes use a damped spring: response 0.42 seconds and damping 0.74 when growing, 0.42 and 0.88 when shrinking ([K38](docs/KEPUTUSAN.md)). Calculate it with the exact solution so it is the same at every refresh rate.
- The target may change midway. The velocity at that moment carries over and does not start from zero.
- Shape and card transitions follow the monitor refresh rate up to 240 Hz ([K24](docs/KEPUTUSAN.md)). Each transition finishes in less than 0.8 seconds.
- The panel header, content and navigation appear in sequence with a 55 ms delay.
- The bottom navigation is dots that open into icons when the cursor comes near.
- The ring makes one turn per 1.6 seconds and is driven by the Windows compositor ([K24](docs/KEPUTUSAN.md)). The panel is not redrawn for the ring or equalizer.
- If nothing is moving, no frames are drawn.
- If Windows animations are turned off, shapes change immediately and content only fades over 150 ms.

---

## 5. Agent integration contract

Separate session events, account meters and per-turn statistics. Deduplicate per source. Do not apply the Claude format to Codex, Antigravity or other agents. The [data contract](docs/KONTRAK-DATA.md) and [integration research](docs/RISET-AGEN.md) govern the fields and behavior of each host.

**Sections 5.1 through 5.5 are specific to Claude Code.**

### 5.1 Limits

Create one `LimitSource` interface with two implementations. Choose the newest value **per window and scope** within the same account context. Ignore old responses that arrive late. Details are in the [data contract](docs/KONTRAK-DATA.md).

**Primary source: the `/usage` report**

Phase 0 candidate command [TEST]. Run it once explicitly before considering scheduling. The experimental SDK schema does not guarantee that the user's CLI version emits the same data.

```text
claude -p "/usage" --output-format stream-json --verbose --safe-mode --no-session-persistence
```

- `--safe-mode` disables user customizations and keeps the normal authentication mechanism. Some managed configuration may still apply. Do not silently replace this flag with `--bare`.
- Working folder: `%LOCALAPPDATA%\Zenlid\probe`, an empty folder.
- Set `ZENLID_PROBE=1`. The hook helper must exit immediately if this variable exists.
- Open it without a console window. The time limit is 30 seconds, then stop the process.
- Read the JSON lines one by one and look for an `assistant` message that has `usage_report`.

The following reference schema is experimental. The parser must accept missing fields.

```typescript
usage_report: {
  rate_limits: {
    limits: Array<{
      kind: string;             // "session", "weekly_all", "weekly_scoped"
      group?: string;
      percent: number;          // 0 to 100
      resets_at: string | null; // ISO 8601
      scope?: { model?: { display_name: string } | null; surface?: { display_name: string } | null } | null;
      severity: string;         // "normal", "warning", "critical"
      is_active: boolean;
    }> | null;
  } | null;
}
```

| `kind` | Shown as |
| --- | --- |
| `session` | 5-hour limit |
| `weekly_all` | Weekly limit |
| `weekly_scoped` | Weekly limit by model or service surface, using the available `display_name` |
| Others | Do not map to 5 hours. Increment an anonymous counter for unknown kinds |

The account must be eligible for the structured report. If there is only text or an empty meter, record that condition. Do not parse localized text with regex.

Schedule after Phase 0 passes, with at most one active process and simultaneous triggers merged

- When Zenlid starts.
- Every 5 minutes if a session is working, every 30 minutes if none is.
- 5 seconds after a session finishes, at least 60 seconds after the last check.
- 30 seconds after the reset time passes.
- When the refresh button is pressed, at least 15 seconds apart.
- On failure, wait 1, 2, 4, then 15 minutes.

**[TEST] in Phase 0:**

- The command above really returns `usage_report` in the installed `claude` version. Older versions only return text.
- Check whether there are signs of model use. Compare usage reports, activity and counters before and after. A percentage that stays constant over 20 runs does not prove zero cost. Stop if there is any indication of inference or cost. See the Phase 0 procedure.
- Its run time and momentary RAM.
- The numbers match `/usage` in the terminal and the usage ring in the desktop app.

**Backup source: status line**

- Off by default. Turned on from the Agents › Claude Code section in settings.
- Reads `rate_limits.five_hour` and `rate_limits.seven_day`, each containing `used_percentage` (0 to 100) and `resets_at` (Unix seconds).
- Both windows are optional and can appear separately after the first API response on a supported subscription. Ignore `spend_limit` when calculating the 5-hour or weekly percentage.
- If the user already has a status line, save the old setting. The helper passes the same stdin to the old command and prints its output unchanged.

**Shared rules**

- Save the last limits to `limits.json` so they appear immediately when the app is opened again.
- If `resets_at` has passed, show `5h --` and `checking…` until new data arrives [PROPOSAL]. Show 0% only if the source reports it.
- Data older than 15 minutes is dimmed. Data older than 6 hours is shown as `--`.
- Never guess the percentage from the number of tokens.

### 5.2 Session status

Hooks call `zenlid-hook.exe`, and that helper sends one message to the app through a named pipe.

| Hook event | New status |
| --- | --- |
| `UserPromptSubmit` | `working`, start counting work time |
| `PreToolUse`, `PostToolUse`, `PostToolUseFailure` | `working`, start time unchanged |
| `PreToolUse` with `tool_name` `AskUserQuestion` | `waiting` |
| `PermissionRequest` | `waiting`, keep the tool name and a safe summary temporarily in memory |
| `Notification` of type `permission_prompt` | `waiting` |
| `Notification` of type `idle_prompt` | Unchanged |
| `Stop` | `done` |
| `StopFailure` | `failed`, save `error` |
| `Interrupt` | `idle` |
| `SessionEnd` | Session removed from the list |
| A Codex, Antigravity, Oh My Pi, OpenCode, or Cursor process disappears after having been seen | All sessions of that agent are removed from the list, even if `SessionEnd` was not sent. Checked every 3 seconds only while there are sessions |
| Others | Ignore |

- The session key is `session_id`. The folder is taken from the last name in `cwd`.
- The session name is read from the session log if there is one, otherwise the folder name is used.
- Events with `agent_id` are kept separate from the parent status. Do not clear the parent's `waiting` status just because a subagent is running. Do not mark the parent as finished from a child event. A `PermissionRequest` from a subagent appears as `waiting` on the parent card until that subagent continues with a tool or sends `SubagentStop`.
- `working` without events for 30 minutes changes to `idle`.
- `done` and `failed` disappear from the closed notch after 10 minutes.
- Display order: `waiting`, `working`, `failed`, `done`, `idle`. The newest is on top.

Rules for the `zenlid-hook.exe event` helper in Phase 0 and v0.1 observation mode

- Size under 500 KB, finishes in under 50 ms, always exits with code 0 and prints nothing. If host data is late or the pipe is busy, the helper may wait up to 250 ms so that permission requests are not lost [PROPOSAL].
- If the app is not running or the pipe does not exist, exit immediately. Claude Code must not slow down or show an error.
- Send only: `session_id`, event name, version metadata, time and origin. Additional fields in the data contract only if needed. Errors are sent as categories. The default summary is the tool name.
- Never send or store prompt content, file content, or tool results.

Example pipe message as one line of UTF-8 JSON. For Claude hook events, `at` contains the raw monotonic QPC counter from the same machine, not Unix time. The counter is used only to order helper process events; the UI uses a local `Instant` for durations. Its value is not stored across reboots.

```json
{"v":1,"at":123456789,"event":"PermissionRequest","session_id":"abc123","project":"transit-00","tool":"Bash","entrypoint":"unknown"}
```

- Pipe name: `\\.\pipe\zenlid-<user SID>-<Windows session>-<profile channel>`. The ACL is only for that user, and remote connections are rejected.
- `entrypoint` is filled from the environment variable that distinguishes terminal and desktop, if there is one. **[TEST]** the variable name.

### 5.3 Tokens and cost estimates

Read session logs at `<claude folder>/projects/<project>/<session>.jsonl` and `<session>/subagents/*.jsonl`.

- The claude folder is `CLAUDE_CONFIG_DIR` if set, otherwise `%USERPROFILE%\.claude`.
- This format is internal and can change. The parser must be tolerant, and a failure only hides the token numbers.
- Take lines with `type: "assistant"`, then `message.id`, `message.model`, `message.usage`, and `timestamp`. Skip the `<synthetic>` model.
- One message can appear on several lines. Count it once per `message.id`, using the last line.
- Read from the last position, do not start over. If the file shrinks, read it again.
- Do one full scan at startup, only of files changed within 7 days. After that, follow folder changes.
- "Today" is counted from midnight local time.
- "This session" is the session shown in the panel header.
- Tokens in the 5-hour column are counted from `resets_at` minus 5 hours. If `resets_at` does not exist, hide them.

**Cost**

- The price table is in `prices.json`, containing input, output, cache read, and cache write prices per model, along with the date and source URL.
- Fill it from Anthropic's official pricing page at implementation time. Do not fill it from memory.
- 5-minute and 1-hour cache writes have different prices. Use the `cache_creation` breakdown if there is one.
- Models not in the table: their tokens are still counted, their cost is not, and a `+` sign is added after the number.

Number format: `950`, `12.3k`, `4M`, `405M`, `1.0B`. From 999.5 million, use the B unit with one decimal, for example `1.0B`.

### 5.4 Agent integration setup

In **Settings › Agent setup**, the user approves **Enable auto setup** once. Zenlid sets up passive hooks in the detected local profiles of Claude Code, Codex, Antigravity, and Oh My Pi. The check is repeated when Zenlid starts or when the user chooses **Scan again**. Old configurations do not turn on this permission through migration. **Installed** means that the hook definition exists; it is not evidence that the agent is working. Codex still asks for a `/hooks` review, and agents that are already open may need to be restarted. There are no permission decisions from the notch.

For the Claude Code configuration, the same flow is available through `zenlid-hook.exe connect`.

1. Find the active Claude Code profile. If `settings.json` does not exist, create an empty object.
2. Read and parse it. If the JSON is broken, stop and show the location. Do not write anything.
3. Copy it to `settings.json.zenlid-backup-<time>`. Keep the last 3 backups.
4. Add one hook group for each event in 5.2. Do not touch other hooks, and preserve the key order.
5. Write to a temporary file, then replace atomically.
6. Read it again and make sure the content is correct. If not, restore the backup.

Example of one group inside the hook list for an event

```json
{
  "hooks": [
    {
      "type": "command",
      "command": "C:/Users/NAME/AppData/Local/Programs/Zenlid/zenlid-hook.exe",
      "args": ["event"],
      "timeout": 5
    }
  ]
}
```

- The form with `args` runs the `.exe` directly without a shell.
- Repeated setup must not duplicate entries or rewrite a configuration that is already correct.
- **Remove Zenlid hooks** revokes the auto setup permission and removes only Zenlid hooks that match the installed definition. Do not replace the user's own hooks or status line. A failure on one host does not block other hosts.
- The uninstaller uses the removal flow before removing the helper; uninstaller behavior remains part of distribution testing.
- Events unknown to older Claude Code versions must not break the settings. `Interrupt` needs Claude Code v2.1.335 or newer, so check the version first. **[TEST]** the behavior of older versions with unknown event names.

### 5.5 Allow or deny from the notch (v0.5)

- Decision mode uses a separate synchronous handler for `PermissionRequest`. Do not register two decision handlers. The 5-second timeout of observation mode does not apply. [PROPOSAL] Test an internal limit of 10 seconds with a hook timeout of 15 seconds. A limit of 25 seconds is only viable with a longer host timeout and a host dialog that stays available.
- Without an answer, the helper exits with code 0 and no output. The permission flow returns to the host according to its mode and policy. Enable this only for interactive hosts with a tested return flow.
- Send one matching answer through stdout. The following two examples are mutually exclusive.

```json
{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}
```

```json
{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"Denied from Zenlid"}}}
```

- Only for requests that can be shown in full and verified. The complete data stays temporarily in memory. For input that is ambiguous, truncated, contains hidden control characters or is potentially sensitive, direct the user to the host without decision buttons. The command is shown in full. If it does not fit, that area can be scrolled, and the Allow button becomes active after scrolling to the bottom.
- The Allow button can only be clicked 500 ms after the notice appears, to prevent accidental presses.
- There is no "allow all", and there is no global shortcut for Allow.
- This feature is off by default.
- **[TEST]** Whether the dialog in the terminal and desktop app stays visible while the hook waits. If the dialog is held back, limit testing to 10 seconds and keep the feature off until the risk is resolved. Cancel the controls when the connection drops. See the [security rules](docs/PRIVASI.md).

---

## 6. Other features

Everything can be turned off. A feature that is off creates no threads, timers, or connections.

### v0.1

**Music and PC audio**

The source of metadata and transport is the Windows media controls (`GlobalSystemMediaTransportControlsSessionManager`), so this works for Spotify, YouTube Music, browsers, and other apps that register there. No login or Spotify API is needed.

**Music page**

- 72 × 72 DIP cover from the Windows `Thumbnail` property when available. Preserve the image ratio and the source's rules. If the app does not send a cover, use the app icon on a plain color. Do not look for covers on the internet.
- Title, artist, and app name. Text that is too long is cut off with an ellipsis.
- Shuffle, previous, play or pause, next, and repeat buttons. Buttons the app does not support are dimmed.
- A position bar that can be clicked and dragged, with elapsed time on the left and remaining time on the right. Hide it if the app does not support it.
- Volume per audio session through Core Audio (`ISimpleAudioVolume`). If the mapping to an app is ambiguous, disable that control. Do not change the volume of the whole PC. Click the icon to mute, turn the mouse wheel over it to change the volume.
- If more than one app is playing audio, prefer the one currently making sound, then the one used last. Click the app name to choose manually.

**Data rules**

- Apps rarely send the position. Calculate it from the last position, the time it was received, and the playback rate, then correct it when new data arrives.
- When the track identity changes, clear the old cover immediately. Only a result that matches the active session and generation may appear. Use the icon while the cover is not yet available.
- If there is no title, use the identity of the eligible player or browser. An audio session without media controls is only a source for recognized players and browsers. Terminals, audio mixers such as VoiceMeeter, and other processes that merely make sound do not enter the Music list.
- The four bars visualize the peak level from `IAudioMeterInformation`, with no claim of a frequency spectrum. Audio is not recorded.

Done when a track change shows in under 1 second, and the supported controls work in Spotify desktop and in YouTube Music in a browser. For an app without metadata, showing the available identity and a sound indicator is enough.

**Monitors and full screen**
- Only on the Windows primary monitor, does not follow the cursor (K20). If the primary monitor changes, the notch moves with it.
- Withstands monitors being unplugged, resolution changes, and different scaling per monitor.
- Hides when there is a full-screen app on the same monitor.

### v0.5

**Lyrics**

- Built earlier at the owner's direction (K35) and off by default. The source is LRCLIB for all players, including Spotify. [Music and lyrics research](docs/MUSIK-DAN-LIRIK.md) explains the limits and risks. Local LRC does not exist yet.
- Match title, artist, album and duration. A 2-second tolerance does not prove that the track version matches. Tracks without an artist or duration are not looked up.
- Try the original title first, then without the album, then without upload notes such as `(Official Video)`. Keep recording version markers such as Live, Remix or Remaster.
- **Settings › Music** stores the choice of three or seven lines for all tracks. In the Music panel, the active line is in the middle; the surrounding lines are dimmer. A separate option shows the words being sung in the closed notch; long lines are split into chunks.
- The line change slides over 250 ms and is in time with the audio, off by at most 200 ms.
- Click a line to jump to that part, if the app supports seeking.
- **Lyrics timing** in Settings shifts the timing of all lyrics, with a limit of ±5 seconds. Per-track corrections from earlier versions are still used. Zenlid stores per-track corrections with a non-cryptographic fingerprint in the local settings, not the track name or lyrics text. A fingerprint is not encryption and does not hide a track that can be guessed.
- Only plain lyrics exist: show them as scrollable text, without highlighting. None: `No lyrics found`. Instrumental track: `Instrumental`.
- Lyrics text is kept only in memory for the last 32 tracks. Test M03 for 10 tracks does not exist yet.
- Send only title, artist, album and duration.

**Pomodoro and timer**

| Setting | Default | Range |
| --- | --- | --- |
| Focus | 25 minutes | 5 to 120 |
| Short break | 5 minutes | 1 to 30 |
| Long break | 15 minutes | 5 to 60 |
| Sessions before a long break | 4 | 2 to 8 |
| Start the next session automatically | Off | |

- Timer page: phase and sequence (`Focus · 1 of 4`), large time, Start, Pause, Skip, and Reset buttons, a round bar with lengths that match the durations, total time (`2h 10m · 4 sessions`), and the number of sessions completed today.
- Switch to a regular countdown mode with choices of 1, 5, 10, and 30 minutes, or enter your own. **Stopwatch** counts up and stays correct after the app is reopened ([K38](docs/KEPUTUSAN.md)).
- The focus length can be chosen in the notch: 15, 25, 45 or 60 minutes. The choice is saved to the settings.
- Sequence: focus, short break, repeated, then a long break. The first Reset restarts the phase, a second Reset within 3 seconds restarts the round.
- Store the finish time, not the remaining seconds, so it stays correct after the PC sleeps or the app is reopened.
- A phase that runs out while the PC sleeps counts as finished, but the next phase does not start by itself.
- When time runs out: a `Focus done · take 5` notice with a button to start the next phase, and a sound.
- While running, the remaining time shows on the left of the closed notch if there is no audio. If there is audio, it shows as a thin line on the bottom edge of the notch.
- Implementation note (K31): the second Reset is not limited to 3 seconds. After the phase is restarted, the button reads `New round` and restarts the round. The next phase only starts by itself if the previous phase ended less than 10 seconds ago and the PC has not just woken from sleep. Skip does not add to today's count. The sound follows Notification sounds, so the `timer.sound` key is not used.

**File shelf**

- When a file is dragged to the 300 x 60 px area at the top center of the screen, the notch opens on the Shelf page. Drop the file anywhere on the panel.
- It holds at most 30 files or folders, with an image preview or the Windows icon. New ones come first, and the list can be scrolled.
- Drag out to another app or folder. The default is to copy, and holding Shift moves.
- Double-click opens the file. Right-click menu: Open, Show in folder, Copy, Copy path, Remove.
- There is a Clear all button, and a setting to remove items from the shelf after they are dragged out. By default they are not removed.
- Only the file location is stored. Removing an item from the shelf never deletes the original file.
- Files that no longer exist appear dimmed with the text `Missing`.
- The shelf contents remain after the app or PC is restarted.
- `Files` and `Clipboard` buttons in the header. `Clipboard` only appears in v1.0.
- Done when it can receive from and drag to File Explorer, a browser, Discord, and VS Code.
- Implementation note (K29): the panel opens when a file is dragged onto the visible notch shape, or held for 200 ms at the center of the top edge while the notch is hidden. The 300 x 60 px area is not monitored because that needs global mouse monitoring. File locations are stored in `%LOCALAPPDATA%\Zenlid\shelf.json`.

**System**

| Card | Main number | Small line | Source |
| --- | --- | --- | --- |
| CPU | Percent of all processors | Thread count | PDH counter `% Processor Utility`, fallback `GetSystemTimes` |
| RAM | Percent used | `9.4 of 16 GB` | `GlobalMemoryStatusEx` |
| GPU | Percent of the busiest engine | `VRAM 2.1 of 8 GB` | PDH counters `GPU Engine` and `GPU Adapter Memory` |
| Disk | Percent of space used | `R 12 MB/s · W 3 MB/s` | `GetDiskFreeSpaceEx` and PDH counter `PhysicalDisk` |

- Use `PdhAddEnglishCounter` so it works on Windows in any language.
- Take readings every 1 second, only while the System page is visible. A 60-second history shows as a small graph on each card.
- The drives shown can be chosen, and there can be more than one. The default is the drive that holds Windows.
- If there are two GPUs, show the busiest one. Click the card to switch.
- Number color: 80% and above `accent`, 95% and above `critical`. For disk, the limits are 90% and 97% of space.
- The GPU shows its temperature as Windows reports it. The CPU only shows one if the mainboard or a running HWiNFO shares it, because Zenlid installs no driver (K61). Each part can be hidden.
- The numbers must differ from Task Manager by at most 5 points under a stable load. Task Manager may calculate CPU differently, so record the comparison. **[TEST]**
- Implementation note (K30): the drive is chosen by clicking the Disk card, starting from the Windows drive, and the choice returns to the start after the app is reopened. Only fixed drives are shown. The disk graph shows read and write traffic, not space. The `cards` and `drives` keys are not used yet.

**Weather.**
- Open-Meteo, without a key. Show the source on the About page and check the terms of use if there is ever a paid version.
- Location: choose a city (default), automatic from Windows after asking for permission, or coordinates.
- City search through Open-Meteo geocoding, with a 300 ms typing delay.
- **Today**: current temperature, feels like, conditions, high and low, humidity, wind, pressure, and the next 6 hours. **Tomorrow**: day summary and chance of rain. **7 days**: one card per day. Update every 30 minutes.
- Without internet, show the last data along with its age.
- Implementation note (K33): weather has its own page after System, with the accent `#5AB8FF`, and is off until the user chooses a location. Coordinates are rounded to two decimals before being sent. Requests use the WinHTTP built into Windows, so there is no additional HTTP client. The last forecast is in `%LOCALAPPDATA%\Zenlid\weather.json` and is deleted when weather is turned off. The closed notch stops showing a temperature older than 3 hours.

**Allow from the notch.** See 5.5.

### v1.0

**System indicators.** Volume, brightness, Caps Lock, low battery, charger. Shown for 1.5 seconds. Does not try to hide the built-in Windows indicators.

**Prayer times.** Done early (K55). Calculated on the PC. Indonesia uses Kemenag: Fajr 20°, Isha 18°, Shafi'i Asr, ihtiyat (precautionary margin) 2 minutes. The method follows the location (K55). The location follows weather unless set separately. Done when the difference from the official Kemenag schedule is at most 2 minutes for 5 cities.

**Clipboard.** Shown on the Shelf page. The last 20 copies, as text and file lists. Encrypted with DPAPI. Skip content marked `ExcludeClipboardContentFromMonitorProcessing` or with `CanIncludeInClipboardHistory` set to 0. There is a clear all button.

**Tasks.** Done early (K65): a short list with done marks and today's `2/5` count. Stored locally in `todo.json`. Due dates are left out.

**Windows notifications.** Needs package identity and user permission. Do this last. If it is too complicated, move it to after 1.0.

**Privacy dot.** A sign when the microphone or camera is in use.

**Theme.** Done early (K56): Black, Graphite, Midnight, Forest, Plum, Light and Glass, with an accent color, border, and size 80 to 120% of the default.

### After 1.0

Screen OCR, quick calculation and exchange rates, translation, Google Calendar, drink reminders.

---

## 7. Settings

`zenlid-settings.exe` is opened from the gear icon, the tray icon, or the right-click menu. The layout is a list of pages on the left and cards on the right. The window fades in while rising, and the page content rises slightly while fading in; both respect the Windows animation preference. The closed notch clock stays exactly in the center, with a heavier weight; the clock in the hover header follows the center of the content area. Every change is saved automatically to `config.json` and takes effect in the notch immediately without a restart; invalid values are explained and not saved. If the notch saves another setting at the same time, the two are merged. The window has no title bar: a red close button is at the top left and the top part of the window can be dragged.

| Page | Contents | Version |
| --- | --- | --- |
| General | Run when Windows starts, hide when an app is maximized or full screen, language | v0.1 |
| Alerts | Active notices, limit thresholds, sound (Zenlid, Windows or your own file), and volume | v0.1 |
| Agents | Host list, connection status and meters per host, global compact meter choice, pin and rotation speed | v0.1 in stages |
| Agent setup | Shared setup consent, recheck, status per host, remove Zenlid hooks | v0.1 |
| Claude Code | Hook status, diagnostics, CLI path and fallback status line | v0.1 |
| Display | Size, distance from the top, contrast outline, closed notch contents (Music, date and time, weather, agents) | v0.1 |
| Appearance | Clock style, hour format, accent color, notch or pill, title space, theme, glass tint | v0.1 |
| Tabs | Order by dragging or Alt+Up/Alt+Down, and hidden tabs | v0.5 |
| Music and lyrics | Ignored apps (v0.1), number of lyrics lines, and lyrics in the closed notch (v0.5) | v0.1 and v0.5 |
| Weather | Location and units | v0.5 |
| Prayer times | Location, later Asr, reminders, sound | v0.1, done early (K55) |
| Fasting | Which fasts, imsak, Hijri date | v0.1, done early (K70) |
| Timer | Focus and break durations, number of sessions, automatic start, sound | v0.5 |
| Shelf and clipboard | Remove after dragging, maximum contents. Clipboard follows in v1.0 | v0.5 |
| System | Cards shown, drives monitored | v0.5 |
| HUD and popups | Active indicators | v1.0 |
| About | Version, updates, license, data sources, open log folder | v0.1 |

The Agents › Claude Code section also shows check results, including whether the `claude` program was found, its version, the hook installation status, the origin of the last event and the time of the last limit reading. The compact meter choice applies to the host card currently shown; meters and reset times come only from that host's provider. A `5-hour` or `Weekly` window is not created if the source does not report it, and reset times are not estimated.

Example `config.json` across versions. [PROPOSAL] Online lyrics are initially off until the user turns them on. `agents.enabled` controls the Agents page. The older setting `claude.enabled` controls the Claude module, while `agents.providers` controls the additional modules. An active module status does not install hooks or approve connections. All keys for future features are passive until the related version is available. The validation rules are in the [data contract](docs/KONTRAK-DATA.md).

```json
{
  "version": 2,
  "agents": {
    "enabled": true, "rotation": "auto", "dwell_ms": 4000, "transition_ms": 320,
    "respect_reduced_motion": true, "show_project_names": false,
    "providers": { "codex": false, "antigravity": false, "gemini_cli": false, "copilot_cli": false }
  },
  "general": { "start_with_windows": true, "auto_update": true, "hide_in_fullscreen": true, "hide_when_idle_minutes": 5, "sounds": true, "sound_volume": 100, "alert_sound": "zenlid", "sound_file": null, "language": "en" },
  "display": { "monitor": "primary", "scale": 125, "offset_top": 0, "style": "notch", "outline": true, "clock_style": "mono", "hours": "auto", "title_width": 130, "accent": "orange", "mascot": true },
  "claude": {
    "enabled": true,
    "cli_path": null,
    "thresholds": [70, 90],
    "right_side": "five_hour",
    "notify": { "permission": true, "done": true, "failed": true, "limit": true, "reset": true },
    "done_min_seconds": 30,
    "statusline_fallback": false,
    "answer_permissions": false,
    "show_cost": true
  },
  "tabs": { "order": ["agents", "music", "timer", "shelf", "tasks", "system"], "hidden": [] },
  "audio": { "enabled": true, "ignored_apps": [], "show_artwork": true, "lyrics": false, "online_lyrics": false, "lyrics_closed": false },
  "timer": { "enabled": true, "focus_min": 25, "short_break_min": 5, "long_break_min": 15, "rounds": 4, "auto_next": false, "sound": true },
  "shelf": { "enabled": true, "max_items": 30, "remove_after_drag": false },
  "system": { "enabled": true, "cards": ["cpu", "ram", "gpu", "disk"], "drives": ["C:"] },
  "weather": { "enabled": true, "location_mode": "city", "city": null, "lat": null, "lon": null, "unit": "c", "show_closed": false },
  "prayer": { "enabled": false, "use_weather_location": true, "remind_minutes": 10 },
  "fasting": { "enabled": true, "imsak_minutes": null, "ramadan": true, "weekly": false, "white_days": false, "arafah_ashura": false, "hijri_shift": 0 }
}
```

- For the v1 to v2 migration, change the tab ID `claude` to `agents` in order and hidden without duplicates. Keep the `claude` block as a provider setting. Do not enable providers, connect accounts or send data as a result of the migration.
- Implementation note (K34): the Tabs page uses the same switches as each feature's page, so turning off a tab also turns off its feature. The `tabs.hidden` key is still respected if filled in manually, and is cleared when that tab is turned on. `tasks` remains in the order but is not shown yet.
- Unknown keys are kept. Missing keys are filled with defaults.
- A corrupt file is renamed to `config.broken.json`, then the app runs with defaults and tells the user.

---

## 8. Architecture

### Repo structure

```text
zenlid/
  Cargo.toml
  crates/
    zenlid-core/       pure logic, no Windows code
    zenlid-app/        zenlid.exe: window, drawing, animation, data sources
    zenlid-hook/       zenlid-hook.exe: event, connect, disconnect, statusline
    zenlid-settings/   zenlid-settings.exe
    zenlid-setup/      Zenlid-Setup.exe and uninstall.exe
  assets/               original icons and sounds
  fixtures/             redacted sample JSON hooks, usage_report, and logs
  docs/                 specifications, and test results in temuan.md
  README.md             project entry point
  PRD-Zenlid.md         product specification
  AGENTS.md             repo working guide
  CLAUDE.md             directions for Claude Code
  tools/package.ps1     installer, ZIP and SHA-256
```

### Contents of `zenlid-core`

| Module | Task |
| --- | --- |
| `limits` | Parse `usage_report` and the status line, merge, expiry, thresholds |
| `sessions` | State change table in 5.2, ordering, expiry |
| `tokens` | Read JSONL, count once per message, totals per day and session |
| `prices` | Load the price table and calculate estimates |
| `view` | Choose the left content, right content, and notice from the current state |
| `format` | Numbers, durations, reset times |
| `spring` | Exact spring |
| `claude_settings` | Add and remove hooks in JSON, without touching the disk |
| `lyrics` | Parse LRC, clean titles, choose the line for the position |
| `playback` | Calculate the track position between two data updates from the app |
| `pomodoro` | Phase order, finish time, recovery after sleep |
| `config` | Schema, defaults, migration |

`zenlid-core` must not import the `windows` crate, and the current time is always a parameter. That way everything can be tested without Windows.

### Flow in `zenlid.exe`

- One main thread holds the window, state, and drawing.
- Each data source runs on its own thread and sends messages to the main thread: limits, pipe, logs, media, lyrics, weather, statistics.
- The main thread never does large disk reads, waits for the network, or waits for another process.
- One instance per user, guarded by a named mutex. A second instance opens the panel and then exits.

### Window

- Popup with `WS_EX_TOPMOST`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`, `WS_EX_NOREDIRECTIONBITMAP`.
- DirectComposition swap chain with premultiplied alpha, drawn with Direct2D.
- Click-through outside the shape, with a window region that follows the current shape.
- Per-monitor DPI v2.
- A lost graphics device is recreated without closing the app.
- If Direct3D RAM exceeds the target, try `UpdateLayeredWindow` with software Direct2D and record the comparison.

### Approved dependencies

`windows`, `serde`, `serde_json` with `preserve_order`, and one small HTTPS client without an async runtime. Anything else must be asked about first. `zenlid-settings` uses native Win32 controls through the `windows` crate ([K22](docs/KEPUTUSAN.md)).

### File locations

| Contents | Location |
| --- | --- |
| Program | `%LOCALAPPDATA%\Programs\Zenlid` |
| Settings | `%APPDATA%\Zenlid\config.json` |
| Data and cache | `%LOCALAPPDATA%\Zenlid` |
| Logs | `%LOCALAPPDATA%\Zenlid\logs`, at most 3 files, 1 MB per file |

---

## 9. Performance, privacy, and security limits

### Performance

**Initial pass limits B01–B03** for the main process in a release build. These limits apply to the exit criteria that mention performance in section 13.

| Condition | RAM | CPU |
| --- | --- | --- |
| Idle, closed | < 30 MB | < 0.5% |
| Agent working, ring spinning | < 35 MB | < 1% |
| Panel open | < 60 MB | < 3% |
| `zenlid.exe` | File size < 5 MB | |

RAM is measured as private working set after 1 hour. CPU is a 5-minute average relative to all processors. CLI, App Server and helper processes are measured separately and also reported as an additional total.

### Optimization targets [PROPOSAL]

Cover all processes added by Zenlid at the same time. Use 1 MB = 1,000,000 bytes. The following figures are engineering targets until there is evidence from Windows.

| ID | Condition | Total RAM | Total machine CPU |
| --- | --- | --- | --- |
| O01 | Idle, passive listener | ≤ 15 MB | < 0.1% |
| O02 | Music and cover | ≤ 20 MB | < 0.3% |
| O03 | One agent session | ≤ 20 MB | < 0.3% |
| O04 | Three sessions taking turns | ≤ 25 MB | < 0.5% |
| O05 | Local music, lyrics and three sessions | ≤ 30 MB | < 1% |
| O06 | Agents panel, three sessions and music | ≤ 40 MB | < 2% |

Measure the cost of opening the panel, switching cards and refreshing quotas separately. The target is zero repeated presents when nothing changes. The [measurement protocol](docs/PERFORMA.md) governs process scope, comparison conditions, idle phases, statistics and how to investigate memory differences.

### Privacy

- There is no telemetry and no Zenlid server.
- Zenlid's direct network requests are limited to Open-Meteo, LRCLIB, and GitHub updates. All of them can be turned off. Phase 0 does not need direct HTTP requests from Zenlid.
- Approved adapters can trigger the official CLI or App Server for quotas. Those processes can communicate with their providers. For Claude, Zenlid can trigger the official CLI for `/usage`. The CLI can contact Claude services using its own mechanism. Do not promise an offline mode while that feature is active.
- Logs never contain commands, prompt contents, track titles, or locations.

### Security

- Do not open `.credentials.json`, Windows Credential Manager, cookies, or the `CLAUDE_CODE_OAUTH_TOKEN` variable. Anthropic forbids developers from collecting, storing, or acting as an intermediary for Claude.ai credentials.
- No network ports are opened.
- Text from outside is shown as plain text. Control characters and direction-reversing characters are removed, so commands cannot be disguised.
- Run `claude` with the full path found from `PATH` or the settings, not through a shell.
- The file shelf only opens files on a user click, and never runs them by itself.
- No DLL injection into other processes and no global keyboard hooks.

---

## 10. Special cases

| Case | Behavior |
| --- | --- |
| `claude` not found | Limits `--`, and an installation link in the Agents › Claude Code section |
| Not logged in | `Sign in to Claude Code`, try again every 30 minutes |
| Using an API key | Hide limits, show tokens and cost |
| `usage_report` missing | Use the status line if it is on. If it is not available, `Limits unavailable`. Suggest an update only if the version really is the cause |
| Offline | Last data along with its age |
| 10 or more sessions | The panel shows 5, then `+5 more` |
| Two sessions ask for permission at the same time | Queue, oldest first, with `1 of 2` |
| Spotify closed while a track is playing | The left side returns to the next content within 2 seconds |
| Ads or podcasts in Spotify | Show the available metadata. The lyrics search usually ends with `No lyrics found` |
| A file on the shelf is on an unplugged drive | Dimmed with `Missing`, back to normal when the drive is connected |
| GPU has no PDH counters | The GPU card is hidden |
| PC wakes from sleep | Check limits after 10 seconds, recalculate all times |
| Time zone or clock changes | "Today" and the reset times are recalculated |
| Explorer restarts | The notch stays on top and its position is restored |
| Folder name with Unicode or spaces | Displays and works normally |
| Another notch app is running | Not detected. Mention it in the installation guide |
| `settings.json` changes during Connect | Compare the file time before writing, start again from the read if it changed |

---

## 11. Testing

**Automated.** Every commit must pass the tests of modules that have entered the active phase, formatting, and Clippy. The following list applies in stages according to the [test plan](docs/PENGUJIAN.md).

- Every row of table 5.2, including unusual orderings.
- `usage_report` complete, partial, `null`, and with a new `kind`.
- Connect then Disconnect produces the original structure and key order, including other hooks, if there were no outside changes. For byte-identical recovery, use the original copy only after making sure there are no user changes.
- Connecting twice does not duplicate entries. Corrupt JSON is not rewritten.
- One message across several JSONL lines is counted once.
- Day changes, time zones, and a reset that has just passed.
- Number formatting at the boundaries: 999, 1,000, 999,499,999, 999,500,000.
- The spring ends at the same target at 60, 100, and 165 Hz.
- LRC with many timestamps per line, empty lines, and `[offset]`.
- Track position when pausing, seeking, and changing speed.
- A full Pomodoro round, a pause in the middle, and the PC sleeping past the end of a phase.
- `cargo clippy` without warnings and `cargo fmt --check`.

**Manual, recorded in `docs/temuan.md`:**

- A terminal session and a desktop app session run at the same time, with correct status.
- Limit numbers match `/usage` and the desktop app.
- Two monitors with different refresh rates, 165 Hz and 100 Hz.
- Full screen, monitor unplugged, PC asleep, and 125% and 150% scaling.
- Synchronization on 10 permitted test materials, and a test that no search happens when lyrics are off.
- Drag files in and out with File Explorer, a browser, Discord, and VS Code.
- CPU, RAM, GPU, and disk numbers compared with Task Manager.
- RAM and CPU after 1 hour and after 24 hours.
- Uninstall, then make sure `settings.json` is clean.

---

## 12. Build and release

- Rust stable, target `x86_64-pc-windows-msvc`. Release profile: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- CI on GitHub Actions uses `windows-latest`: format, clippy, tests, build.
- Per-user installer, without admin rights. Updates preserve settings.
- A release contains the installer, zip, and SHA-256. Code signing is decided before v1.0. Without it, Windows will show a warning.
- Winget after v1.0 is stable.

---

## 13. Work phases

### Phase 0: proof

- [ ] Set up the workspace and CI.
- [ ] Run the `/usage` command in 5.1 and answer every **[TEST]** there.
- [ ] Build a minimal hook helper that records events from the terminal and the desktop app. Save redacted samples to `fixtures/`.
- [ ] Build the notch window with three states containing fake data, spring animation, and click-through.
- [ ] Measure RAM and CPU after 1 hour.
- [ ] Write `docs/temuan.md`.

**Exit criteria:** limits are read without touching the login token, hooks arrive from the terminal and the desktop app, adaptive animation is smooth on a 165 Hz monitor, and RAM is below 30 MB.

If `/usage` fails, test the status line separately with the user's consent. Report the Desktop limitations. If animation or RAM fails, measure the source of the load and the comparison in section 8. Measure the native variant first. Changing the stack requires a separate decision. A change of path does not automatically pass Phase 0.

### Parallel research before the v0.1 decision [PROPOSAL]

- [ ] Test synthetic Claude, Codex and Antigravity sessions, switching between three cards and permission priority.
- [ ] Assess the CLI and Desktop of each, including status without quotas and unknown origins.
- [ ] Test cover delays, source selection and synthetic lyrics without sending Spotify metadata.

The initial Phase 0 exit criteria still apply. Failures of additional adapters are recorded per host. Adding them to a release requires passing results and the owner's decision.

### v0.1 · Agents and Music

- [ ] `zenlid-core` complete for limits, sessions, tokens, formatting, and view, along with its tests.
- [ ] Closed notch, notices, and the Agents tab with Claude details according to section 4.
- [ ] Connect and Disconnect according to 5.4.
- [ ] Panel frame and page switching. [PROPOSAL] Enable cross-host cards in stages after they pass testing.
- [ ] PC audio on the left, and a complete Music page with cover and all controls, without lyrics.
- [ ] Multi-monitor and full screen.
- [ ] Settings: General, Agents including Claude Code, Display, Music, About.

**Exit criteria:** numbers match `/usage`, used by the owner for 2 weeks without a crash, and all performance limits are met.

### v0.5: daily

- [ ] Synchronized lyrics from LRCLIB (K35). Remaining: per-track time shift and the 7-line view.
- [ ] Pomodoro and timer.
- [ ] File shelf.
- [ ] System page: CPU, RAM, GPU, disk.
- [ ] Weather with location settings.
- [ ] Allow from the notch.
- [ ] Related settings pages.

**Exit criteria:** idle RAM of the main process is still below 30 MB with all features enabled, and permission from the notch passes testing: it never allows without a click, and always falls back to the regular dialog if the app is not running.

### v1.0: complete

- [ ] Clipboard, tasks, system indicators, prayer times, privacy dot, theme.
- [ ] Windows notifications, if possible.
- [ ] Installer, updates, and installation guide.

**Exit criteria:** all manual tests pass on two different PCs.

---

## 14. Decisions still open

| Question | Decide no later than |
| --- | --- |
| Open source or closed, free or with a Pro version | Before the first public release |
| Is O01 suitable as a release requirement after being tested on two PCs? | After the native benchmark |
| Support Claude Code in WSL2 | End of Phase 0 |
| Which Codex and Antigravity hosts pass testing and are ready for release? | Evaluation per host after Phase 0 |
| Which lyrics source is eligible? | Before online activation |
| Code signing certificate | Before v1.0 |

---

## 15. Sources

Initial references from 1.3 and documentation checks for draft 1.6. The [source list](docs/REFERENSI.md) separates documentation facts from evidence that is still needed.

- [Claude Code: hooks](https://code.claude.com/docs/en/hooks)
- [Claude Code: status line](https://code.claude.com/docs/en/statusline)
- [Claude Code: desktop app](https://code.claude.com/docs/en/desktop)
- [Claude Code: non-interactive mode](https://code.claude.com/docs/en/headless)
- [Claude Code: CLI flags](https://code.claude.com/docs/en/cli-reference)
- [Agent SDK TypeScript: `SDKUsageReport`](https://code.claude.com/docs/en/agent-sdk/typescript)
- [Claude Code: credential and brand rules](https://code.claude.com/docs/en/legal-and-compliance)
- Feature references: [WacOS](https://github.com/renzyxreal/WacOS), [Nusa](https://nusalabs.app/), [Nutch](https://github.com/fmgoliveira/nutch)

The `.jsonl` session log format is not officially documented. The details in 5.3 must be checked against the original files in Phase 0.
