# Zenlid

Zenlid is a native Windows 11 notch in development. The design places media on the left and coding-agent sessions on the right so you can check what needs attention without switching windows. Permission requests are handled in the app that raised them.

**Current status:** v0.1 development build, not a release. Phase 0 hardware and host validation is still in progress. Use `--demo` for synthetic data without connecting an account.

## Try the prototype

1. Clone the repository or download and extract its ZIP from GitHub.
2. Open [the HTML prototype](design/Zenlid-Prototype-v1.6.html) in Edge or Chrome.
3. Select **Agen berikutnya** to advance to the next agent. Use **Simulasi izin** to preview a permission request and **Selesai di Claude** to dismiss it.

The prototype uses synthetic data and runs offline without accounts. Its controls are in Indonesian. You can also browse [all 12 designs](design/Zenlid-UI-v1.6.svg).

## Build on Windows

You need Windows 11 x64, Git, Rust stable through rustup, and Visual Studio or Visual Studio Build Tools with the **Desktop development with C++** workload and a Windows SDK. See [Microsoft's Rust setup guide](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup).

Run these commands in PowerShell:

```powershell
git clone https://github.com/meryzennn/zenlid.git
cd zenlid
rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --component rustfmt,clippy
cargo +stable-x86_64-pc-windows-msvc build --locked --workspace --release --target x86_64-pc-windows-msvc
```

Keep `zenlid.exe`, `zenlid-settings.exe`, and `zenlid-hook.exe` together in `target\x86_64-pc-windows-msvc\release\`. The notch uses Win32, DirectComposition, Direct2D, and DirectWrite.

## Run Zenlid

```powershell
.\target\x86_64-pc-windows-msvc\release\zenlid.exe
```

Click the Zenlid icon in the system tray to open **Settings**. Right-click the tray icon or the notch for **Settings**, **Pause for 1 hour**, or **Quit**. Windows may place the tray icon in the hidden icons menu (`^`).

Hover over the notch to open it. Click the left side for Music and the right side for Agents, or use the dots at the bottom to switch pages.

| Page | What it does |
| --- | --- |
| **Agents** | Shows what each coding agent is doing. **Limits** lists the 5-hour and weekly limits of every account. |
| **Music** | Controls what Windows is playing, with artwork, seeking, per-app volume and synchronized lyrics. |
| **Timer** | **Focus** alternates sessions with breaks, **Stopwatch** counts up, and **Timer** counts down. |
| **Shelf** | Keeps files that you drag to the top center of the screen. |
| **System** | Shows CPU, memory, GPU and disk with a graph of the last minute. |
| **Weather** | Shows the forecast for a place that you choose. |

Settings saves every change by itself. Close it with the red button, and drag its top edge to move it.

In **Settings › Tabs**, drag the pages into the order you want. With the keyboard, select one and press Alt+Up or Alt+Down. Turning a page off also stops its background work.

### Music and lyrics

Click the app name to switch players and drag the timeline to seek. Click the speaker to mute, or drag its slider for the volume. If the player shows its own volume slider to Windows accessibility, as Rustify does, the two move together. In a browser and in other players the slider sets the volume of that app in Windows, which covers every tab and leaves the slider inside the app where it is. Unsupported controls are hidden or dimmed.

Turn on **Show lyrics** in **Settings › Music** to follow the words below the player, or click the speech bubble on the Music page. This sends the title, artist, album and length of each song to [LRCLIB](https://lrclib.net). Click a line to jump to it. Choose 3 or 7 lines, and use **Lyrics timing** if the words run early or late. Lyrics without timestamps can be scrolled, but do not follow playback.

### Timer

Pick 15, 25, 45 or 60 minutes for **Focus**, or any length in Settings. The arrow repeats the current session, and a second click starts the round over. **Timer** takes 1, 5, 10 or 30 minutes, or any length from the buttons or the wheel. The closed notch shows the time left, or a thin line at the bottom while a player has the left side. A running timer survives a restart and alerts you when it ends.

### Shelf, System and Weather

Drag an item out of the shelf to copy it, or hold Shift to move it. Double-click opens it and right-click shows more actions. The shelf only remembers where files are, so removing an item never deletes the file.

System measures only while its page is open. Click a card with the switch icon to see another GPU or drive.

Weather needs a city, coordinates or Windows location from Settings. It then asks [Open-Meteo.com](https://open-meteo.com/) for the forecast twice an hour, with the position rounded to about 1 km. The city search uses the same service. Weather data is licensed under CC BY 4.0, and the free service is for non-commercial use.

### Alerts and sounds

**Settings › Alerts** decides what may interrupt you: permission requests, finished or failed work, and usage limits. Set the **Volume** for alerts and the timer there. Zenlid has one sound for work that is finished and another for an agent that needs you; **Play** lets you hear both. You can also pick the Windows sound or **My file**, an MP3, WAV or WMA of your own. Alerts play up to 10 seconds of it. The timer keeps its own tone. If the file is moved or cannot be played, you hear the Zenlid sound.

### Size and appearance

**Settings › Display** changes the size of the notch and its distance from the top. If the text is hard to read, raise **Size** to 110–125%. **Minimal notch** shrinks the closed notch while nothing plays. **Show in the closed notch** picks what it contains: music, date and time, weather, and the agent with its limit.

### Connect your agents

In **Settings › Agent setup**, select **Enable auto setup** once. Zenlid installs passive hooks for detected Claude Code, Codex, Antigravity, Oh My Pi, OpenCode (1 and 2), Cursor and Pi profiles, and checks again at startup. **Scan again** finds newly initialized profiles without restarting Zenlid. Restart agents that were open during setup. In Codex, use `/hooks` to review and trust Zenlid; the app does not grant trust for you.

**Remove Zenlid hooks** turns off automatic setup and removes matching Zenlid handlers. Foreign hooks and third-party status lines are preserved. `zenlid-hook.exe connect` and `disconnect` remain available for isolated testing with `CLAUDE_CONFIG_DIR`. Usage refreshes through each agent’s own command; token totals and API cost are Claude Code only.

Answer requests in the agent itself. **Limits** in the header of Agents lists the 5-hour and weekly limits of every connected agent, whether it runs or not. Oh My Pi signs in to accounts of other providers, so its accounts appear under their owner as **OMP account 1**, **2** and so on. An account that Claude Code or Codex already shows is not repeated. The round arrow reads all limits again, for example after you sign out of an account. Scroll when there are more than seven. OpenCode, Cursor and Pi report activity, but have no command for account limits. Cursor does not tell when it waits for an approval. With one session, Agents opens its usage. With several, select a session and click the front card for its usage. Hover over a column for details. API-price estimates are not subscription charges; `+` means incomplete pricing. Missing data is not zero. Project names are hidden by default.

## Run the native demo

Exit Zenlid first, then run:

```powershell
.\target\x86_64-pc-windows-msvc\release\zenlid.exe --demo
```

The notch appears at the top center of the primary display. Hover over it to expand it, or click the left side for Music or the right side for Agents. Move the pointer away to collapse it. In the open panel, switch pages using the centered **Agents** and **Music** tabs. Use **Test notice** or right-click to show a demo notice, and **Clear notice** to clear the oldest pending demo notice. **Exit preview** is separate from the tabs.

The clock shows local Windows time and updates at the next minute. The expanded panel also shows the date. The notch animates size changes when Windows animation effects are enabled. With effects disabled, it changes size immediately.

Starting Zenlid again opens the panel in the running preview. Only one preview instance runs per Windows user in the current desktop session.

With Windows animations enabled, the compact agent card rotates through Codex, Claude, and Antigravity every four seconds. The media area stays in place. In the **Agents** panel, choose **Request** next to any demo session to queue a notice, then choose **Clear** to resolve it. The oldest pending notice stays on top and pauses rotation until the queue clears. The panel keeps your selected page while a notice is pending. Click the notice banner to open **Agents** without changing the queue.

In the demo's **Agents** panel, click **Test limits** to cycle Claude through a 5-hour reading of 0% with no weekly reading, a weekly-only report, cached readings while offline, a timeout, a missing CLI, and back to both readings. `--` means no reading, not zero. Pin Claude to see the compact label. These examples never call Claude, change your session selection, or resolve a request. For a missing CLI, see the [official setup guide](https://code.claude.com/docs/en/setup).

The activity ring turns once every 1.6 seconds in the demo and while the passive Claude preview reports work. It moves to the panel header when expanded. Requests pause it. Turning off Windows animations keeps the ring static and stops rotation on the last readable card, if one was visible.

With a Windows contrast theme enabled, the native preview uses the system colors for text, borders, the background, and selected controls. Changing the theme does not require restarting Zenlid.

Titles that are too long for their slot end with an ellipsis. The clock and agent card stay in place.

If Windows resets the graphics device, the preview tries to redraw once without losing the current tab, pin, or pending notices.

In the demo's **Agents** panel, the selected session is featured on a stack above the two other sessions. Click a row to feature it, or choose **Pin** to keep it on the notch. A pending demo request puts the banner above the session list, without clearing the pin. When the queue empties, the pinned session returns to the stack. **Unpin** or select another row to resume rotation. Pins last until the preview exits.

The number beside **Agents** counts sessions across all pages. A `+` means the preview reached its session limit. In the demo, click the pink audio icon in the upper right to open **Music** without losing your pin or dismissing a notice. It represents the demo track, not audio from your PC.

Scroll over the compact demo card or the cards in **Agents** to cycle sessions in either direction. A pin or pending request blocks manual cycling. Scroll elsewhere in the open panel to switch between **Agents** and **Music**. Partial wheel steps expire after a 250 ms pause. If the Claude list shrinks to one page while you scroll through it, that gesture stays in the list instead of switching tabs. The notch stays passive, so wheel input depends on Windows sending scroll events to inactive windows.

Clicking during a rotation selects the card whose text was visible when you pressed the mouse button. If both labels were hidden, the panel shows **Choose a session** instead. Releasing over a different control cancels the click.

The notch follows the main display selected in Windows and shrinks to a clock and status when idle. With **Hide when maximized or full-screen** on, the notch stays for about a second after an app covers the screen, then slides away. It slides back when the screen is free. Hold the pointer at the top center to reveal it without changing focus; move away to hide it again. The notch also hides after 5 minutes without playing music, active agents or alerts, and returns on new activity. Change the delay or turn it off with **Hide when idle** in Settings. Windows display power-off always hides the notch. Exclusive fullscreen may prevent the overlay from appearing. Pending notices stay queued when hidden.

After the PC wakes, the notch checks the main display again. It stays hidden if the display is still off. When it returns, it shows the oldest pending request or the compact notch; the last tab is still available when you reopen the panel.

When Windows Explorer recreates the taskbar, the notch restores its position and stays above other windows without taking focus.

If `tools/Measure-NotchIdle.ps1` stops because the notch left its compact state, check `interruptionReason` in the run's `summary.json`. It distinguishes system suspend, fullscreen on the main display, display power off, both fullscreen and display off, an unexpected shape, and an unknown hide. It does not record other apps' names or window titles. Interrupted runs do not count toward the baseline.

Close any running preview before measuring. The tool opens its own preview and closes it even if setup fails before the first sample.

### Send a synthetic event

With the preview open, run either command from the repository root:

```powershell
.\target\x86_64-pc-windows-msvc\release\zenlid-hook.exe --demo-notice
.\target\x86_64-pc-windows-msvc\release\zenlid-hook.exe --demo-clear
```

The first command shows a demo permission notice and the second clears it. Both use a local named pipe. You can try them without an AI account or a hook installed in another app.

### Try the passive Claude preview

Exit the normal preview first. In a **new PowerShell window**, run the following from the repository root. These commands use a temporary profile name and synthetic events. They do not launch Claude, install hooks, or read a configuration file.

```powershell
$bin = '.\target\x86_64-pc-windows-msvc\release'
$run = [guid]::NewGuid().ToString('N')
$env:CLAUDE_CONFIG_DIR = Join-Path $env:LOCALAPPDATA "Zenlid\test\$run\claude"
$events = Get-Content .\fixtures\claude-hooks.jsonl
Start-Process "$bin\zenlid.exe" -ArgumentList '--claude-preview'
```

Once the notch shows **Waiting for Claude events**, run these lines individually:

```powershell
$events[1] | & "$bin\zenlid-hook.exe" event
$events[2] | & "$bin\zenlid-hook.exe" event
$events[5] | & "$bin\zenlid-hook.exe" event
$events[6] | & "$bin\zenlid-hook.exe" event
```

The first session asks for Bash permission, the second asks a question, and the last two events resume the first session and mark the second as failed. Only Claude can answer a request. Zenlid shows a short label for known tools, never the command or arguments. A matching permission notification does not add another row while that session is waiting.

Click the notice to inspect the Agents panel. Session numbers are temporary aliases. Waiting sessions appear first, oldest first. With more than three sessions, use **Prev**, **Next**, or the mouse wheel over the rows. Click the banner above the list or on Music to return to the oldest waiting session. If a different session takes priority before you release the mouse button, click again. Exit the preview and close the test shell when finished.

The working timer starts at a new prompt or the first observed tool activity. It includes time spent waiting for your answer and freezes on **Done** or **Failed**. After 30 minutes without another event, **Working** becomes **Idle**. Finished results leave the compact notch after 10 minutes but stay in the Agents list until the session ends.

A finished turn stays finished until a new prompt or session end. The preview remembers the last 64 ended session IDs in memory. Only a prompt stamped later than the recorded end can reopen one of those sessions. Older deliveries cannot clear a newer notice. These checks use the helper's start time, not a verified host turn ID.

The passive preview requires the matching isolated profile path above. The `event` helper ignores probes, malformed input and input over 256 KiB. A subagent's permission request appears on its parent session until that subagent continues or stops. Other subagent activity never finishes the parent. The preview shows the latest observed status, not a live connection check. It does not read account limits or transcripts. Claude Code 2.1.358 has been checked with an isolated profile, both non-interactively and with one approved permission dialog. Permission notices only appear when Claude actually asks, so sessions in `auto` mode may never show one. Claude Desktop is still unverified.

## Run the checks

```powershell
cargo +stable-x86_64-pc-windows-msvc fmt --all -- --check
cargo +stable-x86_64-pc-windows-msvc clippy --locked --workspace --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-msvc test --locked --workspace
```

On Windows, the workspace tests create and draw all three notch shapes, verify the window regions, and check that the helper exits silently. The local transport tests cover malformed input, stalled clients, duplicate state changes, and cancellation on shutdown. See the [validation log](docs/temuan.md) for results.

## Project layout

| Path | Purpose |
| --- | --- |
| `crates/zenlid-core` | Platform-independent Rust library for application logic |
| `crates/zenlid-app` | Native Win32 notch, renderer, quota, token and media workers |
| `crates/zenlid-settings` | Native Settings window and connection diagnostics |
| `crates/zenlid-hook` | Passive event helper and local named pipe transport |
| `design/` and `fixtures/` | Offline prototype, editable designs, and synthetic scenarios |
| `docs/` | Architecture, roadmap, privacy requirements, test plans, and results |

The renderer uses Direct2D, DirectWrite, and DirectComposition. The app is designed to redraw on changes and stop presenting frames when idle. The idle targets of 15 MB or less and under 0.1% CPU, along with smooth animation at 165 Hz, still require measurement.

See the [product specification](PRD-Zenlid.md), [architecture](docs/ARSITEKTUR.md), [roadmap](docs/ROADMAP.md), [Phase 0 plan](docs/FASE-0.md), and [contributor instructions](AGENTS.md). Most project documents are in Indonesian.

## License

Zenlid is available under the [MIT License](LICENSE). The bundled fonts, [Geist](assets/fonts/Geist-OFL.txt) and [JetBrains Mono](assets/fonts/JetBrainsMono-OFL.txt), are under the SIL Open Font License 1.1.
