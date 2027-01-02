<div align="center">

<img src="docs/images/hero.png" alt="Zenlid, a living notch for Windows 11" width="100%">

<br>

**Your music, your coding agents and your day, in the one strip of screen you never use.**

![Windows 11](https://img.shields.io/badge/Windows%2011-x64-0a84ff?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-native%20Win32-ff7a1a?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-5fd38a?style=flat-square)
![Status](https://img.shields.io/badge/status-beta-a78bfa?style=flat-square)

**[Try it in your browser](https://zenlid.0x5zen.dev)** · [Install](#install) · [First steps](#first-steps) · [What it does](#what-it-does) · [Make it yours](#make-it-yours) · [Privacy](#privacy) · [Build it](#build-it-yourself)

</div>

## Why

You start a coding agent, put on a song and move to another window. A minute later you wonder whether the agent is done, whether it waits for you, and how much of the limit is left. Zenlid answers that at the top of your screen, without a window to switch to and without taking your keyboard.

It is written in Rust straight on Win32, Direct2D and DirectComposition. There is no browser inside: the three programs together are about 4 MB.

<a href="https://zenlid.0x5zen.dev/#video"><img src="docs/images/video.jpg" alt="Watch Zenlid in 27 seconds" width="100%"></a>

## What it does

<img src="docs/images/pages.png" alt="Agents, music, timer, system, weather, prayer times and to-do, and the menu of a right click" width="100%">

| Page | In short |
| --- | --- |
| **Agents** | Live sessions of Claude Code, Codex, Antigravity, Oh My Pi, OpenCode, Cursor and Pi, and the 5-hour and weekly limits of those that report them |
| **Music** | Anything that Windows plays: artwork, seeking, volume, and lyrics that follow the song |
| **Timer** | Focus sessions with breaks, a stopwatch and a countdown. Type any time you like |
| **Control Center** | Wi-Fi, Bluetooth, dark mode, brightness, the volume of each app, screenshots and the song, like on a Mac |
| **System** | CPU, memory, GPU with its temperature, disk and network over the last minute |
| **Weather** | Now, tomorrow and 7 days, with a sky that moves |
| **Prayer times** | A sky that follows the sun of your city, a countdown to the next prayer or to iftar, and a reminder |
| **To-do** | Type a task, tick it off, and watch it go |
| **Shelf** | Drop files on the notch and drag them out somewhere else, and keep the last 20 things you copied |

Agents, Music, Timer, Control Center and System are on from the start. Turn the others on in **Settings › Tabs**.

### A Control Center like on a Mac

<img src="docs/images/control.png" alt="The Control Center with switches, sliders and the song, and the drawer that opens above the bar with more pages" width="100%">

Wi-Fi, Bluetooth, dark mode and the lock are one click away. Drag the thick sliders for the brightness of your displays and the volume of your PC. Only what your PC has is shown.

<img src="docs/images/sound.png" alt="The volume of the PC and of each app, and the page for screenshots" width="100%">

**Every app at its own volume.** Click **Sound** to turn a game down and leave your call alone. Zenlid sets the volume in Windows itself, so both always show the same.

**Screenshots** of one screen, an area that you draw, or all screens at once. The notch is never in the picture. It is copied as well, so **Ctrl+V** puts it into your chat right away, or you drag the small picture there.

### A timer for any time

<img src="docs/images/timer.png" alt="A time of 1:30 is typed on the Timer page, and then it runs" width="100%">

Click the big time and type: `130` is one minute and 30 seconds, and `13000` is an hour and a half. **Enter** starts it. In **Focus** you type minutes, and they stay for your next sessions.

### A list that cheers you on

<img src="docs/images/todo.png" alt="The To-do page while a task is ticked off, and when everything is done" width="100%">

Click the line, type, press Enter. A finished task is crossed out with a little confetti and moves down. When nothing is left, Zenlid celebrates with you. The notch only takes your keyboard after you click that line or the time of the timer, and **Esc** gives it back.

### It warns you before the battery is empty

<img src="docs/images/battery.png" alt="The notch tells that the charger is plugged in, that the battery is low, and that it is almost empty" width="100%">

On a laptop, the notch tells when the charger comes or goes. At 20% it warns you, and again at 10% and 5%, with a sound if your alerts have one.

### The sky is alive

<img src="docs/images/rain.gif" alt="Rain falling behind the Weather page" width="58%" align="right">

Rain falls, snow drifts, stars twinkle and lightning flashes behind the forecast. The picture only moves while you look at the page. If you turned animations off in Windows, it stays still.

<br clear="both">

<img src="docs/images/weather.png" alt="Sun, night, rain, thunderstorm, snow and fog on the Weather page" width="100%">

### Every prayer has its sky

<img src="docs/images/prayer.png" alt="The Prayer page at dawn, at noon, on a fast day before iftar, and at night" width="100%">

The sun travels past the prayers of the day, and the moon takes over at night. A mosque stands below them, with waves from its minarets when it is time.

**Do you fast?** The page shows imsak, fills up until iftar, and tells you when your next fast is. Choose yours in **Settings › Tabs › Prayer times › Fasting**: Ramadan, Mondays and Thursdays, the white days, Arafah and Ashura.

### Zenlid has moods

<img src="docs/images/moods.png" alt="The Zenlid mascot calm, asleep, with headphones, typing, waving, happy, worried, focused, in the rain, in the sun, cold, hot and praying" width="100%">

It nods to your music, types while an agent works, waves when one needs you and takes out an umbrella when it rains. Do you want it to sit still? Turn that off in **Settings › General**.

### It knows when to leave

<img src="docs/images/goodbye.gif" alt="The Zenlid mascot falling asleep before the notch hides" width="46%" align="left">

Open a game or a full-screen video and Zenlid dozes off, then slides out of the way. Touch the top center of the screen to bring it back. It returns by itself once the screen is free.

<br clear="both">

## Make it yours

<img src="docs/images/clocks.png" alt="Ten clock styles: Mono, Clean, Dots, Pixels, Segments, Flip, Nixie, Bubble, Analog and Binary" width="100%">

<img src="docs/images/themes.png" alt="Themes of the notch: Black, Graphite, Midnight, Forest, Plum, Light, Neo brutalism, Terminal and Retro" width="100%">

<img src="docs/images/settings.png" alt="The Appearance page in Settings" width="52%" align="right">

- Ten **clock styles**, from Mono to flip cards, a glowing Nixie tube, hands and binary, in 12 or 24 hours
- Ten **themes**, from Black and Midnight to Glass, Neo brutalism, Terminal and Retro
- Six **accent colors**
- A **notch** at the edge or a **floating pill**
- As much **room for song titles** as you like
- What the closed notch shows: music, clock, weather, agent
- Your own **fasts**, imsak and Hijri date
- Pages in any **order**. The first five stand in the bar, and what you turn off is gone with its alerts
- Your own **alert sound** and volume
- **Frames per second**, and power saving for a laptop
- Size, distance from the top, outline and auto-hide

Every change saves by itself.

<br clear="both">

## Install

You need **Windows 11** on a 64-bit PC (x64) and about 5 MB of space. There is nothing else to install and no account to make. Zenlid was tested on versions 23H2 and 24H2 so far. It was not made for Windows 10, and nobody has tried it on a PC with an ARM processor.

1. Download **[Zenlid-Setup.exe](https://github.com/meryzennn/zenlid/releases/download/v0.1.0-beta.17/Zenlid-Setup.exe)**, or pick a version from [Releases](https://github.com/meryzennn/zenlid/releases). `Zenlid-Portable.zip` runs without installing.
2. Run it and choose **Install Zenlid**, or **Choose another folder** first. It installs for your user only and needs no administrator.
3. Look at the top center of your screen. The tray icon opens **Settings**.

**Remove it** under **Windows Settings › Apps › Installed apps**. That also takes its hooks out of your agents.

### Windows says "Windows protected your PC"

That is SmartScreen. It warns about programs that are new and have no digital signature, which costs money. It means that Windows does not know the file yet, not that it found something. Microsoft Defender finds no threats in Zenlid. Your browser may say that the file is not commonly downloaded, for the same reason.

1. Download only from [Releases](https://github.com/meryzennn/zenlid/releases) on this page.
2. Compare the file with `SHA256SUMS.txt` from the same release. In PowerShell:

   ```powershell
   Get-FileHash .\Zenlid-Setup.exe
   ```

3. If the two match, choose **More info › Run anyway**.

If your browser holds the download back, open its download list and choose to keep the file. On a PC with **Smart App Control**, Windows blocks unsigned programs that it does not know, and offers no way around it.

Do you want to be sure? All of the source is here, and you can [build it yourself](#build-it-yourself). If an antivirus names a threat in Zenlid, please [tell us](https://github.com/meryzennn/zenlid/issues) which one and what it says.

### Updates

Zenlid looks for a new version once a day and installs it in a quiet moment, when nothing plays and no agent works. Turn that off in **Settings › General**, or check by hand in **Settings › About**.

## First steps

<img src="docs/images/tour.png" alt="Four stops of the tour that Zenlid gives when it starts for the first time" width="100%">

Zenlid shows you around when it starts for the first time. In short:

1. **Open it.** Move the mouse to the top center of the screen. Move away and it closes.
2. **Turn the pages.** Scroll over the open notch, or move to the dots at the bottom, which turn into icons. With more than six pages on, point at the last icon: a small drawer opens with the rest, one click away.
3. **Connect your agents.** Open **Settings › Agents › Agent setup**, select **Enable auto setup**, and restart the agents that were open. In Codex, trust the hooks with `/hooks`.
4. **Pick your pages.** Weather, prayer times, to-do and the shelf are in **Settings › Tabs**. Weather and prayer times need your city, which you type in **Settings › Tabs › Weather**.
5. **Make it yours.** Theme, clock and accent color are in **Settings › Appearance**, size and position in **Settings › Display**.

Did you skip the tour? Right-click the tray icon and choose **Show the tour**, or use **Take tour** in **Settings › About**. If you cannot see the notch, a maximized window or a full-screen app covers it: touch the top center of the screen, or turn **Hide when maximized or full-screen** off in **Settings › General**.

## Good to know

Hover over the notch to open it. Click the left side for music and the right side for agents. Scroll or use the dots to change pages. Right-click for a short menu: Settings, Lock, the tour, a break of one hour, and Quit. **Lock** keeps the notch closed when the pointer passes over it, so that only a click opens it. If it is hidden, unlock it from the tray icon.

<details>
<summary><b>Connect your agents</b></summary>

In **Settings › Agents › Agent setup**, select **Enable auto setup** once. Zenlid installs passive hooks for detected Claude Code, Codex, Antigravity, Oh My Pi, OpenCode (1 and 2), Cursor and Pi profiles, and checks again at startup. **Scan again** finds newly initialized profiles without restarting Zenlid. Restart agents that were open during setup. In Codex, use `/hooks` to review and trust Zenlid; the app does not grant trust for you.

**Remove Zenlid hooks** turns off automatic setup and removes matching Zenlid handlers. Foreign hooks and third-party status lines are preserved. `zenlid-hook.exe connect` and `disconnect` remain available for isolated testing with `CLAUDE_CONFIG_DIR`. Usage refreshes through each agent’s own command; token totals come from Claude Code, Codex and Antigravity, and the API cost from Claude Code only.

Answer requests in the agent itself. **Limits** in the header of Agents lists the 5-hour and weekly limits of every connected agent, whether it runs or not. Oh My Pi signs in to accounts of other providers, so its accounts appear under their owner as **OMP account 1**, **2** and so on. An account that Claude Code or Codex already shows is not repeated. The round arrow reads all limits again, for example after you sign out of an account. Scroll when there are more than seven. OpenCode, Cursor and Pi report activity, but have no command for account limits. Cursor does not tell when it waits for an approval. With one session, Agents opens its usage. With several, click one to open it. Click **Claude Code** in **Limits** for its tokens of today and the last 7 days. Hover over a column for details. API-price estimates are not subscription charges; `+` means incomplete pricing. Missing data is not zero. Project names are hidden by default.

</details>

<details>
<summary><b>Music and lyrics</b></summary>

Click the app name to switch players and drag the timeline to seek. Click the speaker to mute, or drag its slider for the volume. If the player shows its own volume slider to Windows accessibility, as Rustify does, the two move together. That also works while the player is minimized. Zenlid then wakes its window for a tenth of a second, without showing it. In a browser and in other players the slider sets the volume of that app in Windows, which covers every tab and leaves the slider inside the app where it is. Unsupported controls are hidden or dimmed.

Most pages have their settings behind their name in **Settings › Tabs**. Turn on **Show lyrics** under **Music** there to follow the words below the player, or click the speech bubble on the Music page. This sends the title, artist, album and length of each song to [LRCLIB](https://lrclib.net). Click a line to jump to it. Choose 3 or 7 lines, and use **Lyrics timing** if the words run early or late. Lyrics without timestamps can be scrolled, but do not follow playback.

</details>

<details>
<summary><b>Timer</b></summary>

Pick 15, 25, 45 or 60 minutes for **Focus**, or any length in Settings. The arrow repeats the current session, and a second click starts the round over. **Timer** takes 1, 5, 10 or 30 minutes, or any length from the buttons or the wheel. Or click the big time and type one of up to 24 hours. The digits come in from the right, like on a microwave oven. **Enter** starts it and **Esc** forgets it. In **Focus** you type minutes, from 5 to 120. The closed notch shows the time left, or a thin line at the bottom while a player has the left side. A running timer survives a restart and alerts you when it ends.

</details>

<details>
<summary><b>Shelf, clipboard, volume, System and Weather</b></summary>

Drag an item out of the shelf to copy it, or hold Shift to move it. Double-click opens it and right-click shows more actions. The shelf only remembers where files are, so removing an item never deletes the file.

**Clipboard** in the header of the Shelf shows your last 20 copied texts and file lists. Click one to copy it again. It is off until you select **Turn on**, because people copy secrets. The list is encrypted for your Windows account and stays on your PC. Copies that an app marks as private, as many password managers do, are never kept. Pictures and texts over 100,000 characters are left out. Turning it off in **Settings › Tabs › Shelf** deletes the list, and so does turning off the Shelf.

The notch shows the volume of your PC and Caps Lock for a moment when they change. Windows still shows its own volume bar as well. On a laptop it also shows when you plug in or unplug the charger, and warns at 20, 10 and 5%. Above a full-screen app you only hear the warning. Turn all of this off in **Settings › Alerts**.

System shows CPU, memory, GPU, disk, network and how long the PC has been on. It measures only while its page is open. **Settings › Tabs › System** decides which parts you see. The GPU tells its temperature. Most processors need a driver for that, so theirs only appears if the PC or a running HWiNFO shares it. Click a card with the switch icon to see another GPU or drive.

Weather needs a city, coordinates or Windows location from Settings. It then asks [Open-Meteo.com](https://open-meteo.com/) for the forecast twice an hour, with the position rounded to about 1 km. The city search uses the same service. Weather data is licensed under CC BY 4.0, and the free service is for non-commercial use.

</details>

<details>
<summary><b>Sound and screenshots</b></summary>

Both are in the Control Center. **Sound** has the default output of Windows at the top and a row for each app that plays, also on another output. An app appears once it has opened a sound, just like in the mixer of Windows. Drag a slider, or scroll over it for steps of 2%. Scroll over the names when there are more apps than fit. **Settings › Tabs › Control Center** shows the volume as 64% or as 64. Zenlid only reads the volumes while the page is open.

**Screenshots** has three buttons. With more than one display, **Screen** lets you click the one you want. **Area** lets you drag a box. **Esc** or a right click cancels both. Pictures are PNG files in `Pictures\Zenlid`, or in another folder from **Settings › Tabs › Control Center**. Each one is also copied, unless you turn that off there. The last one stays on the page: drag it into an app, click it to open it, or choose **Show in folder**. You can set a shortcut for **Area** there too, like **Ctrl+Shift+S**. Zenlid then hears only that combination and no other key. It sends the pictures nowhere, but a folder that OneDrive backs up is copied to your OneDrive. Videos with copy protection come out black, and HDR colors can look different.

</details>

<details>
<summary><b>Control Center</b></summary>

Click a tile to switch Wi-Fi, Bluetooth or dark mode. **Unavailable** means that a key on your PC turned the radio off, or that Windows does not let apps change it. If your mouse or keyboard uses Bluetooth, it stops working when you turn that off. **Screenshot** opens the page for screenshots, and a click on its title leads back. **Lock** locks the PC like Win+L.

**Display** sets the brightness of a built-in screen, and of up to three monitors that accept it over their cable. They stand from left to right, like on your desk. Some monitors only accept it in certain picture modes, or after you turn on **DDC/CI** in their own menu. If a slider jumps back, the monitor did not take the new value. **Sound** is the volume of Windows, and the round button mutes it. Click the word **Sound** for the volume of each app. Scroll over a slider for small steps. Zenlid only reads all of this while the page is open.

</details>

<details>
<summary><b>Prayer times</b></summary>

Turn them on in **Settings › Tabs › Prayer times**. Zenlid calculates them on your PC. The place comes from Weather, or from another city that you type, and decides the rules: Kemenag in Indonesia, JAKIM in Malaysia, MUIS in Singapore, Umm al-Qura in Arabia, and so on. The bottom of the page says which. A reminder can come 5, 10 or 15 minutes before. At the time itself you hear a soft tone or your own adhan file, also in a full-screen game. Click the banner to stop the sound.

The times match the published tables within two minutes. Check them against your local mosque, especially in the mountains.

**Fasting.** People start Ramadan on different days in different places. Zenlid calculates the Hijri date from the moon by the rule of your place: MABIMS for Indonesia, Malaysia, Singapore and Brunei, and the Umm al-Qura calendar elsewhere. It was checked against the official dates of Indonesia from 2022 to 2027 and the calendar of Malaysia for 2026 and 2027. If your authority or community decides otherwise, move the date by a day in **Settings › Tabs › Prayer times › Fasting**. Imsak is 10 minutes before Fajr in those four countries and off elsewhere, and you can change that too. It only shows when you fast. On a day that you fast, you hear when imsak and iftar begin.

</details>

<details>
<summary><b>Alerts and sounds</b></summary>

**Settings › Alerts** decides what may interrupt you: permission requests, finished or failed work, and usage limits. Set the **Volume** for alerts and the timer there. Zenlid has one sound for work that is finished and another for an agent that needs you; **Play** lets you hear both. You can also pick the Windows sound or **My file**, an MP3, WAV or WMA of your own. Alerts play up to 10 seconds of it. The timer keeps its own tone. If the file is moved or cannot be played, you hear the Zenlid sound.

</details>

## Privacy

Zenlid has no account, no server and no telemetry. Prompts and answers are never stored or sent, login files are never opened, and Zenlid cannot answer an agent for you. It only takes a picture of your screen when you ask for one. That goes into your folder and onto your clipboard, and nowhere else.

| It contacts | When | What it sends |
| --- | --- | --- |
| [Open-Meteo](https://open-meteo.com/) | After you choose a place for the weather, or search a city | The place, rounded to about 1 km, or the name you type |
| [LRCLIB](https://lrclib.net) | After you turn on lyrics | Title, artist, album and length of the song |
| [GitHub](https://github.com/meryzennn/zenlid/releases) | Once a day, unless you turn updates off | Nothing about you |

Limits come from each agent’s own command, which uses its own connection. See the [privacy notes](docs/PRIVASI.md) for details.

## Build it yourself

You need Windows 11 x64, Rust stable through rustup, and Visual Studio Build Tools with **Desktop development with C++**.

```powershell
git clone https://github.com/meryzennn/zenlid.git
cd zenlid
.\tools\package.ps1
```

The installer is then in `target\dist`. The [developer guide](docs/DEVELOPMENT.md) covers the demo mode, the tests and the project layout.

## Status

This is a **beta**. So far it was tried on one PC and one laptop, so expect rough edges on others. Known gaps: macOS and Linux are out of scope, exclusive full-screen games may hide the notch entirely, and OpenCode, Cursor and Pi do not report account limits. The pictures above use sample data.

## License

[MIT](LICENSE). Zenlid also includes [Geist](assets/fonts/Geist-OFL.txt) and [JetBrains Mono](assets/fonts/JetBrainsMono-OFL.txt) and a few Rust libraries, all listed in [THIRD-PARTY.txt](THIRD-PARTY.txt). Product names and marks belong to their owners, who are not involved in Zenlid.
