# Zenlid

Zenlid is a native Windows 11 notch in development. The design places media on the left and coding-agent sessions on the right so you can check what needs attention without switching windows. Permission requests are handled in the app that raised them.

**Current status:** Phase 0. You can try the animated native Windows notch with synthetic agent and media data or open the offline HTML prototype. Account integrations and an installer are still pending.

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

Cargo writes `zenlid.exe` and `zenlid-hook.exe` to `target\x86_64-pc-windows-msvc\release\`. The preview uses Win32, DirectComposition, Direct2D, and DirectWrite through the `windows` crate.

## Run the native preview

```powershell
.\target\x86_64-pc-windows-msvc\release\zenlid.exe
```

The notch appears at the top center of the primary display. Hover over it to expand it, or click the left side for Music or the right side for Agents. Move the pointer away to collapse it. Right-click the notch to show or clear the demo notice. The expanded panel also has **Test demo notice** and **Exit preview** controls.

The clock shows local Windows time and updates at the next minute. The expanded panel also shows the date. The notch animates size changes when Windows animation effects are enabled. With effects disabled, it changes size immediately.

Starting Zenlid again opens the panel in the running preview. Only one preview instance runs per Windows user in the current desktop session.

With Windows animations enabled, the compact agent card rotates through Codex, Claude, and Antigravity every four seconds. The media area stays in place. In the **Agents** panel, choose **Request** next to any demo session to queue a notice, then choose **Clear** to resolve it. The oldest pending notice stays on top and pauses rotation until the queue clears. The panel keeps your selected page while a notice is pending.

The activity ring turns once every 1.6 seconds in the demo and while the passive Claude preview reports work. It moves to the panel header when expanded. Requests pause it, and disabling Windows animations keeps it static.

In **Agents**, click a demo session's name to show it next, or choose **Pin** to keep it on the notch. Pending requests take priority over a pin. When the queue empties, the pinned session returns. **Unpin** or select another row to resume rotation. Pins last until the preview exits.

Scroll over the compact demo card or the rows in **Agents** to cycle sessions in either direction. A pin or pending request blocks manual cycling. Scroll elsewhere in the open panel to switch between **Agents** and **Music**. The notch stays passive, so wheel input depends on Windows sending scroll events to inactive windows.

Clicking during a rotation selects the card whose text was visible when you pressed the mouse button. If both labels were hidden, the panel shows **Choose a session** instead. Releasing over a different control cancels the click.

The notch only appears on the main display chosen in Windows settings, and follows it when you pick another one. It hides when the foreground app goes borderless fullscreen on that display or when Windows reports that the session display is off. Pending notices stay queued and appear when the notch returns.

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

Click the notice to inspect the Agents panel. Session numbers are temporary aliases. Waiting sessions appear first, oldest first. With more than three sessions, use **Prev**, **Next**, or the mouse wheel over the rows. Click the banner above the list or on Music to return to the oldest request. Exit the preview and close the test shell when finished.

The working timer starts at a new prompt or the first observed tool activity. It includes time spent waiting for your answer and freezes on **Done** or **Failed**. After 30 minutes without another event, **Working** becomes **Idle**. Finished results leave the compact notch after 10 minutes but stay in the Agents list until the session ends.

A finished turn stays finished until a new prompt or session end. The preview remembers the last 64 ended session IDs in memory. Only a prompt stamped later than the recorded end can reopen one of those sessions. Older deliveries cannot clear a newer notice. These checks use the helper's start time, not a verified host turn ID.

The `event` helper requires the matching isolated profile path above. It ignores probes, malformed input and input over 256 KiB. A subagent's permission request appears on its parent session until that subagent continues or stops. Other subagent activity never finishes the parent. The preview shows the latest observed status, not a live connection check. It does not read account limits or transcripts. Claude Code 2.1.358 has been checked with an isolated profile, both non-interactively and with one approved permission dialog. Permission notices only appear when Claude actually asks, so sessions in `auto` mode may never show one. Claude Desktop is still unverified.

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
| `crates/zenlid-app` | Native Win32 notch preview and renderer |
| `crates/zenlid-hook` | Passive event helper and local named pipe transport |
| `design/` and `fixtures/` | Offline prototype, editable designs, and synthetic scenarios |
| `docs/` | Architecture, roadmap, privacy requirements, test plans, and results |

The planned renderer uses Direct2D, DirectWrite, and DirectComposition. The app is designed to redraw on changes and stop presenting frames when idle. The idle targets of 15 MB or less and under 0.1% CPU, along with smooth animation at 165 Hz, still require measurement.

See the [product specification](PRD-Zenlid.md), [architecture](docs/ARSITEKTUR.md), [roadmap](docs/ROADMAP.md), [Phase 0 plan](docs/FASE-0.md), and [contributor instructions](AGENTS.md). Most project documents are in Indonesian.

## License

The project owner has yet to choose a license.
