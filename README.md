<div align="center">

<img src="docs/images/hero.png" alt="Zenlid, a living notch for Windows 11" width="100%">

<br>

**Your music, your coding agents and your day, in the one strip of screen you never use.**

![Windows 11](https://img.shields.io/badge/Windows%2011-x64-0a84ff?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-native%20Win32-ff7a1a?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-5fd38a?style=flat-square)
![Status](https://img.shields.io/badge/status-beta-a78bfa?style=flat-square)

[Install](#install) · [What it does](#what-it-does) · [Make it yours](#make-it-yours) · [Privacy](#privacy) · [Build it](#build-it-yourself)

</div>

## Why

You start a coding agent, put on a song and move to another window. A minute later you wonder whether the agent is done, whether it waits for you, and how much of the limit is left. Zenlid answers that at the top of your screen, without a window to switch to and without taking your keyboard.

It is written in Rust straight on Win32, Direct2D and DirectComposition. There is no browser inside: the three programs together are about 4 MB.

## What it does

<img src="docs/images/pages.png" alt="The six pages of Zenlid: agents, limits, music, timer, system and weather" width="100%">

| Page | In short |
| --- | --- |
| **Agents** | Live sessions of Claude Code, Codex, Antigravity, Oh My Pi, OpenCode, Cursor and Pi, and the 5-hour and weekly limits of those that report them |
| **Music** | Anything that Windows plays: artwork, seeking, volume, and lyrics that follow the song |
| **Timer** | Focus sessions with breaks, a stopwatch and a countdown |
| **Shelf** | Drop files on the notch and drag them out somewhere else |
| **System** | CPU, memory, GPU, disk and network over the last minute |
| **Weather** | Now, tomorrow and 7 days, with a sky that moves |

### The sky is alive

<img src="docs/images/rain.gif" alt="Rain falling behind the Weather page" width="58%" align="right">

Rain falls, snow drifts, stars twinkle and lightning flashes behind the forecast. The picture only moves while you look at the page. If you turned animations off in Windows, it stays still.

<br clear="both">

<img src="docs/images/weather.png" alt="Sun, night, rain, thunderstorm, snow and fog on the Weather page" width="100%">

### It knows when to leave

<img src="docs/images/goodbye.gif" alt="The Zenlid mascot falling asleep before the notch hides" width="46%" align="left">

Open a game or a full-screen video and Zenlid dozes off, then slides out of the way. Touch the top center of the screen to bring it back. It returns by itself once the screen is free.

<br clear="both">

## Make it yours

<img src="docs/images/clocks.png" alt="Five clock styles: Mono, Clean, Dots, Pixels and Segments" width="100%">

<img src="docs/images/settings.png" alt="The Appearance page in Settings" width="52%" align="right">

- Five **clock styles**, in 12 or 24 hours
- Six **accent colors**
- A **notch** at the edge or a **floating pill**
- As much **room for song titles** as you like
- What the closed notch shows: music, clock, weather, agent
- Pages in any **order**, and off when you do not need them
- Your own **alert sound** and volume
- Size, distance from the top, outline and auto-hide

Every change saves by itself.

<br clear="both">

## Install

1. Download **[Zenlid-Setup.exe](https://github.com/meryzennn/zenlid/releases/download/v0.1.0-beta.1/Zenlid-Setup.exe)**, or pick a version from [Releases](https://github.com/meryzennn/zenlid/releases). `Zenlid-Portable.zip` runs without installing.
2. Run it and choose **Install Zenlid**. It installs for your user only and needs no administrator.
3. Look at the top center of your screen. The tray icon opens **Settings**.

> [!NOTE]
> Zenlid is not code-signed yet, so Windows SmartScreen may say *Windows protected your PC*. Compare the file with `SHA256SUMS.txt`, then choose **More info › Run anyway**.

**Updates.** Zenlid looks for a new version once a day and installs it in a quiet moment, when nothing plays and no agent works. Turn that off in **Settings › General**, or check by hand in **Settings › About**.

**Remove it** under **Windows Settings › Apps › Installed apps**. That also takes its hooks out of your agents.

## Good to know

Hover over the notch to open it. Click the left side for music and the right side for agents. Scroll or use the dots to change pages.

<details>
<summary><b>Connect your agents</b></summary>

In **Settings › Agent setup**, select **Enable auto setup** once. Zenlid installs passive hooks for detected Claude Code, Codex, Antigravity, Oh My Pi, OpenCode (1 and 2), Cursor and Pi profiles, and checks again at startup. **Scan again** finds newly initialized profiles without restarting Zenlid. Restart agents that were open during setup. In Codex, use `/hooks` to review and trust Zenlid; the app does not grant trust for you.

**Remove Zenlid hooks** turns off automatic setup and removes matching Zenlid handlers. Foreign hooks and third-party status lines are preserved. `zenlid-hook.exe connect` and `disconnect` remain available for isolated testing with `CLAUDE_CONFIG_DIR`. Usage refreshes through each agent’s own command; token totals and API cost are Claude Code only.

Answer requests in the agent itself. **Limits** in the header of Agents lists the 5-hour and weekly limits of every connected agent, whether it runs or not. Oh My Pi signs in to accounts of other providers, so its accounts appear under their owner as **OMP account 1**, **2** and so on. An account that Claude Code or Codex already shows is not repeated. The round arrow reads all limits again, for example after you sign out of an account. Scroll when there are more than seven. OpenCode, Cursor and Pi report activity, but have no command for account limits. Cursor does not tell when it waits for an approval. With one session, Agents opens its usage. With several, click one to open it. Click **Claude Code** in **Limits** for its tokens of today and the last 7 days. Hover over a column for details. API-price estimates are not subscription charges; `+` means incomplete pricing. Missing data is not zero. Project names are hidden by default.

</details>

<details>
<summary><b>Music and lyrics</b></summary>

Click the app name to switch players and drag the timeline to seek. Click the speaker to mute, or drag its slider for the volume. If the player shows its own volume slider to Windows accessibility, as Rustify does, the two move together. In a browser and in other players the slider sets the volume of that app in Windows, which covers every tab and leaves the slider inside the app where it is. Unsupported controls are hidden or dimmed.

Turn on **Show lyrics** in **Settings › Music** to follow the words below the player, or click the speech bubble on the Music page. This sends the title, artist, album and length of each song to [LRCLIB](https://lrclib.net). Click a line to jump to it. Choose 3 or 7 lines, and use **Lyrics timing** if the words run early or late. Lyrics without timestamps can be scrolled, but do not follow playback.

</details>

<details>
<summary><b>Timer</b></summary>

Pick 15, 25, 45 or 60 minutes for **Focus**, or any length in Settings. The arrow repeats the current session, and a second click starts the round over. **Timer** takes 1, 5, 10 or 30 minutes, or any length from the buttons or the wheel. The closed notch shows the time left, or a thin line at the bottom while a player has the left side. A running timer survives a restart and alerts you when it ends.

</details>

<details>
<summary><b>Shelf, System and Weather</b></summary>

Drag an item out of the shelf to copy it, or hold Shift to move it. Double-click opens it and right-click shows more actions. The shelf only remembers where files are, so removing an item never deletes the file.

System shows CPU, memory, GPU, disk, network and how long the PC has been on. It measures only while its page is open. Click a card with the switch icon to see another GPU or drive.

Weather needs a city, coordinates or Windows location from Settings. It then asks [Open-Meteo.com](https://open-meteo.com/) for the forecast twice an hour, with the position rounded to about 1 km. The city search uses the same service. Weather data is licensed under CC BY 4.0, and the free service is for non-commercial use.

</details>

<details>
<summary><b>Alerts and sounds</b></summary>

**Settings › Alerts** decides what may interrupt you: permission requests, finished or failed work, and usage limits. Set the **Volume** for alerts and the timer there. Zenlid has one sound for work that is finished and another for an agent that needs you; **Play** lets you hear both. You can also pick the Windows sound or **My file**, an MP3, WAV or WMA of your own. Alerts play up to 10 seconds of it. The timer keeps its own tone. If the file is moved or cannot be played, you hear the Zenlid sound.

</details>

## Privacy

Zenlid has no account, no server and no telemetry. Prompts and answers are never stored or sent, login files are never opened, and Zenlid cannot answer an agent for you.

| It contacts | When | What it sends |
| --- | --- | --- |
| [Open-Meteo](https://open-meteo.com/) | After you choose a place for the weather | The place, rounded to about 1 km |
| [LRCLIB](https://lrclib.net) | After you turn on lyrics | Title, artist, album and length of the song |
| [GitHub](https://github.com/meryzennn/zenlid/releases) | Once a day, unless you turn updates off | Nothing about you |

Limits come from each agent’s own command, which uses its own connection. See the [privacy notes](docs/PRIVASI.md) for details (in Indonesian).

## Build it yourself

You need Windows 11 x64, Rust stable through rustup, and Visual Studio Build Tools with **Desktop development with C++**.

```powershell
git clone https://github.com/meryzennn/zenlid.git
cd zenlid
.\tools\package.ps1
```

The installer is then in `target\dist`. The [developer guide](docs/DEVELOPMENT.md) covers the demo mode, the tests and the project layout.

## Status

This is a **beta**. It is developed and used on one PC so far, so expect rough edges on others. Known gaps: macOS and Linux are out of scope, exclusive full-screen games may hide the notch entirely, and OpenCode, Cursor and Pi do not report account limits. The pictures above use sample data.

## License

[MIT](LICENSE). Zenlid also includes [Geist](assets/fonts/Geist-OFL.txt) and [JetBrains Mono](assets/fonts/JetBrainsMono-OFL.txt) and a few Rust libraries, all listed in [THIRD-PARTY.txt](THIRD-PARTY.txt). Product names and marks belong to their owners, who are not involved in Zenlid.
