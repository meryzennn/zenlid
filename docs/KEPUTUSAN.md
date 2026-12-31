# Product decision log

[Home](../README.md) · [PRD](../PRD-Zenlid.md)

The **Base** status follows PRD 1.3. **Clarification** resolves an ambiguity without adding features. **Proposal** needs review before it becomes release behavior.

| ID | Status | Decision and rationale |
| --- | --- | --- |
| K01 | Base | Write from scratch in Rust and Win32. Study the WacOS visual experience without copying its implementation or assets |
| K02 | Clarification | The compact number means quota used, to stay consistent with the 70/90 thresholds. Show the remainder in the tooltip |
| K03 | Base | The clock at the top and tabs at the bottom follow revision 1.3. The mockup with top tabs becomes a content reference |
| K04 | Clarification | Local status, account quota and estimated API cost are three different things. Do not guess any of them from the others |
| K05 | Clarification | PermissionRequest is the source for fast notices. Notification is the fallback. The 5-second passive mode is not used to wait up to 25 seconds for a decision |
| K06 | Proposal | When the reset time passes, show checking and an empty number until confirmed. The alternative, 0%, could give the impression that the quota has recovered |
| K07 | Proposal | Online lyrics are off until enabled. The old on-by-default setting would send song metadata as soon as the feature is available |
| K08 | Proposal | Prefer a passive window. Do not promise a universal Esc if it can only be obtained through global keyboard monitoring |
| K09 | Proposal | Initial limit for synchronous decisions is 10 seconds with a 15-second hook timeout, only after separate testing of each host |
| K10 | Proposal | When the origin marker is unavailable, use unknown. Do not guess terminal or Desktop from the folder name |

## Revision 1.5

| ID | Status | Impact |
| --- | --- | --- |
| K11 | Owner's direction | Expand the current research to Codex CLI and Desktop, Antigravity and other agents. A single Agents tab replaces the Claude tab |
| K12 | Proposal | One card per parent. 4-second rotation and 320 ms motion. Attention overrides pin |
| K13 | Proposal | Separate the meter source from the session. Keep the source's time labels and units |
| K14 | Proposal | Album art follows the Windows thumbnail. Lyrics in Zenlid are only for eligible material. Spotify is directed to its own official feature |
| K15 | Proposal | Research does not enable hosts, write user settings or change the release date |

## Questions that do not need to block the prototype yet

| When | Question | Evidence for making the choice |
| --- | --- | --- |
| End of Phase 0 | Is the status line fit to be the primary source if the probe fails? | Presence of meters on each plan and support for Desktop without a terminal |
| End of Phase 0 | Is WSL2 support needed? | The owner's needs and evidence of safe local communication |
| Before v0.5 | Are direct decisions safe per host? | H05 and H06, callback order and host behavior after cancellation |
| After proof | Which Codex and Antigravity hosts are ready? | Tests of events, quota, passive output and overhead per version |
| Before public distribution | The MIT license and free of charge are already decided (K36). Check dependencies and service terms | Distribution rights for assets, dependencies and the terms of each service |
| Before v1.0 | How will releases be signed? | Publisher identity, cost, installer verification and updates |

Record decision changes with the date, choice, rationale, impact, evidence and the owner's approval. Keep the history if measurement results change an initial assumption.

## Revision 1.6

| ID | Status | Impact |
| --- | --- | --- |
| K16 | Proposal | Compare the O01 total addition of ≤ 15 MB with the Nusa observation after aligning the definitions. Keep B01–B03 as the initial thresholds |
| K17 | Design | The per-screen SVGs are editable. The HTML works as a local simulation. The product renderer remains Rust and Win32 |
| K18 | Proposal | Prefer official hooks and snapshots. Local session files are only a tested fallback and do not prove the activity of all Desktop chats |
| K19 | Design | The passive permission preview directs the user to the host. Direct decision buttons wait for tests of a later version |

## 28 December 2026

| ID | Status | Impact |
| --- | --- | --- |
| K20 | Owner's direction | The notch only appears on the Windows primary monitor. The follow-cursor option in the PRD is removed |
| K21 | Owner's direction | All v0.1 development may proceed without waiting for the manual Phase 0 tests. This replaces the pure A1/A2 exception so that independent tasks do not stall. Exit criteria, release approval and test profile isolation still apply |

## 29 December 2026

| ID | Status | Impact |
| --- | --- | --- |
| K22 | Owner's direction | `zenlid-settings.exe` uses native Win32 controls through the `windows` crate, without a new toolkit or dependency. Its smooth shapes are drawn with the GDI+ built into Windows. The release build is 528,384 bytes. As a consequence, layout, DPI and high contrast are maintained by hand. Opening time and accessibility have not been measured |
| K23 | Owner's direction | The nine hours of B01–B03 measurement will not be run. The limits remain unproven and their replacement has not been decided |
| K24 | Owner's direction | Animations are matched to the prototype. Transitions follow the monitor refresh rate, replacing the 75 fps cap. The ring and equalizer run in the compositor at the monitor refresh rate, replacing 30 fps. B02 no longer measures a 30 fps ring |
| K25 | Owner's direction | Music shows players and browsers, not the mixer or terminals. Windows media sessions still support other players that register; sound without a session only becomes a source for recognized players or browsers. Browsers do not show a lyrics button |
| K26 | Owner's direction | The live notch is reduced to 80% of the design grid and narrows further when there is no activity. Full screen still hides the notch, but hovering over the middle of the top edge opens it temporarily without taking focus. The existing full-screen option controls this behavior |
| K27 | Owner's direction | The notch hides after several minutes without activity and reappears on hover over the middle of the top edge or on new activity. The owner approved the default of 5 minutes, with the options Off, 1, 5 and 10 minutes |
| K28 | Owner's direction | The quick countdown (part of B2) is done before v0.5. This does not open up Pomodoro or other v0.5 features. The sound uses a tone made by Zenlid, follows Notification sounds and is still heard when full screen covers the notch, unless Pause mode is active |
| K29 | Owner's direction | The file shelf (B3) is done before v0.5. This does not open up Clipboard or other v0.5 features. Zenlid only stores file locations and never accepts a drop as a move. Dragging out copies, and moves only if Shift is held |
| K30 | Owner's direction | The System page (B4) is done before v0.5. This does not open up other v0.5 features. The CPU number follows the utility measure like Task Manager, because busy time from `GetSystemTimes` differs by more than 5 points under load |
| K31 | Owner's direction | Pomodoro (the rest of B2) is done before v0.5. The Timer page has Focus and Countdown modes, and only one runs at a time. The double reset is replaced by two visible steps: Reset, then New round |
| K32 | Owner's direction | Weather (B5) is approved, with the location set from Settings |
| K33 | Owner's direction | Weather (B5) is done before v0.5. This does not open up other v0.5 features. It has its own page and is off by default. The free Open-Meteo service is for noncommercial use only, so a paid or ad-supported version would require a subscription or another source |
| K34 | Owner's direction | Tab settings (B7) are done before v0.5. One switch per feature, shown on the Tabs page and on the feature's own page, so that no tab is hidden but still working |
| K35 | Owner's direction | Lyrics may use the internet, and songs from Spotify are also looked up on LRCLIB. This replaces the K14 and K25 limits for lyrics, and is done before v0.5 without opening up other v0.5 features. It stays off until enabled (K07). Lyrics are not written to disk. The owner has been told that Spotify's developer rules prohibit integration with lyrics from other services; Zenlid does not use the Spotify Platform, and how the rules apply is not clear. Review again before wide or commercial distribution |
| K36 | Owner's direction | Weather is shown by default. Without a chosen location there are no network requests, and its page points to Settings. Zenlid is free, open source and not sold, in line with the Open-Meteo noncommercial limit in K33. Its license is MIT |
| K37 | Owner's direction | Codex, Antigravity and Oh My Pi (omp) are done before v0.5 for session status. Each is connected with a click on the Other agents page. Quota, tokens and answering permissions from the notch are not included. `agents.providers` in the configuration is not used; the hook file in each agent determines the connection |
| K38 | Owner's direction | The notch look follows the owner's reference style with artwork made in-house: curved shoulders, clock, `percent \| window`, **Minimal notch**, **Date & time**, dot navigation, dot digits in Timer, **Stopwatch**, and Today, Tomorrow and 7 days weather. The Timer accent stays purple. The weather source moves from the notch to Settings, where the CC BY 4.0 attribution is still shown |
| K39 | Owner's direction | Codex, Antigravity and omp limits are read through each one's official command after that agent is connected: `codex app-server`, `agy usage --json` and `omp usage --json`. This replaces the quota limit in K37. Zenlid does not read login files and only keeps the percentage and reset time in memory. The schedule is the same as Claude: 5 minutes while something is working, 30 minutes when idle. Threshold alerts are still only for Claude |
| K40 | Owner's direction | The internal ban on using agent logos in the PRD, UX and findings is removed at the owner's direction so that agent logos can be bundled. The owner has been told that Zenlid's MIT license does not cover vendor trademark rights (Anthropic, OpenAI, Google, etc.); check each vendor's permission before public distribution |
| K41 | Owner's direction | Apply automatic setup for the passive Claude Code, Codex, Antigravity, and Oh My Pi adapters, following the Code Island pattern. Global consent replaces the per-agent buttons in K37. Restart or review the hook in the host when needed. An SVG does not prove adapter support. This does not change the rules on permissions, test profile isolation, or releases |
| K42 | Owner's direction | Passive adapters are extended to OpenCode, Cursor and Pi. OpenCode uses one global plugin that serves versions 1 and 2, Cursor uses `~/.cursor/hooks.json`, Pi uses a global extension. The K41 automatic setup also applies to all three. None of the three has an official command for account quota, so only activity and model are shown. Cline, Roo Code and ChatGPT Desktop are not supported yet: they are not installed or do not have a sufficient contract. A settings folder alone is not evidence that an agent is installed |
| K43 | Owner's direction | Alerts can use the owner's own MP3, WAV or WMA files, with a volume of 0–100% in Settings › Alerts. The volume also applies to the Timer tone, but that tone is still made by Zenlid (K28). Files play for at most 10 seconds through the player built into Windows, without a new dependency. If a file cannot be opened, the Windows sound is used |
| K44 | Owner's direction | Geist and JetBrains Mono (SIL OFL 1.1) are bundled unmodified in `assets/fonts` and replace Segoe UI Variable. The owner proposed JetBrains Mono; it is used for numbers only because setting all text in monospace cuts off song titles sooner. The new logo, a face with a notch and closed eyes (eyelid = lid), was chosen by the owner and drawn in PhotoCraft; its source is in `assets/logo`. This is an asset exception to the rule of drawing from scratch |
| K45 | Owner's direction | The default alert sounds are made in-house and are distinct: rising twice when an answer is needed, falling when done. Windows sounds and the user's own files can still be selected (K43). Settings saves automatically, without Save, Reload or minimize, with a red close button on the left. The Music volume controls all audio streams belonging to that app |
| K46 | Owner's direction | The Music volume moves the slider inside the player, not just the Windows volume. Zenlid finds it through Windows accessibility in the window of the player that is making sound, and only reads or changes a slider named volume. Browsers are excluded because this turns on accessibility for all pages; there the Windows volume is still used |
| K47 | Owner's direction | The closed notch fits tightly around its content on both sides. The clock stands between the two and may shift from the center of the screen; this replaces the centered clock in K38. Song titles are cut with an ellipsis at 130 DIP, which can be changed to 90, 180 or 240 in Settings › Appearance. Lyrics still get 172 DIP because each line has a different length |
| K48 | Owner's direction | The Zenlid face mascot falls asleep for 1.6 seconds before the notch hides because the screen is covered or idle. It does not appear when the notch returns, when a notification closes, or when Windows animations are off. This replaces the mascot postponement in the roadmap |
| K49 | Owner's direction | The clock has five styles: Mono, Clean, Dots, Pixels and Segments. Settings gets an Appearance page with clock style, 12/24-hour format, six accent colors, notch or pill shape, title space and mascot. The accent color tints the ring, highlights and selections in the notch and Settings. Warnings (`Needs you`, limit at 70% and above, high load, offline) stay orange so they do not blend in with the safe color |
| K50 | Owner's direction | The Weather and System pages may move while visible: 30 and 15 frames per second. They stop when the page is closed or Windows animations are off, so the rule of no active drawing when idle still applies. System adds network and PC uptime |
| K51 | Owner's direction | The per-user installer is made in-house (`zenlid-setup`), without new tools or dependencies. The version becomes `0.1.0-beta.1`. This is a test package, not a Phase 0 pass or a public release; publishing on GitHub still waits for the owner's instruction |
| K52 | Owner's direction | Automatic updates through GitHub Releases, on by default and can be turned off in Settings › General. Only copies installed by the installer update themselves. The installer must match the SHA-256 from GitHub and is run when the notch is quiet. That hash is not a signature: anyone who controls the repo controls the updates. Code signing must still be decided before v1.0 |
| K53 | Owner's direction | `v0.1.0-beta.1` is published on GitHub as a prerelease so that people can download it. Phase 0 has still not passed. The owner has been told that the exe is not signed yet and that agent logo trademark rights (K40) have not been dealt with |
| K54 | Owner's direction | All Markdown files are written in English. This replaces the earlier rule in `AGENTS.md` that project documents are in Indonesian. File names stay as they are, so existing links keep working. The HTML prototype and its boards are not Markdown and keep their Indonesian labels |
| K55 | Owner's direction | Prayer times are done early. They have a tab, a reminder before the time, and a sound. The times are calculated on the PC, so only the city search uses the internet. The location follows Weather or is another city, and decides the method: there is nothing to choose, except the later Asr of the Hanafi school. In a full-screen game only the sound plays. The feature is off for new users |
| K56 | Owner's direction | Themes are done early: Black, Graphite, Midnight, Forest, Plum, Light and Glass, for the notch and Settings. A theme maps the grays and keeps every color with a meaning. Glass blurs the desktop behind the notch; Settings stays black with it. Glass becomes opaque when Windows transparency effects are off or power is saved |
| K57 | Owner's direction | The mascot shows what is going on: music, work, a request, a finished or failed session, focus, weather, heat, prayer and night. It lives inside the notch only, in the header, in banners, in empty pages and in place of `Idle`. It can be turned off in Settings › General |
| K58 | Owner's direction | A banner about an agent carries the logo of that agent, with a dot for finished, waiting or failed. This replaces the ring that was the same for every agent |
| K59 | Owner's direction | Codex and Antigravity get the usage page of Claude Code: this session or the last 7 days, both limits, and today. Codex tells its tokens through its own app server. For Antigravity, Zenlid reads token counts from the local conversation databases, and nothing else of them. This extends K39 |
| K60 | Owner's direction | Frames per second can be Adaptive, 30, 60 or 90. Adaptive follows the display for transitions and uses 60 for the Weather and System pages, which replaces 30 and 15 in K50. Power saving is Auto (on battery), Off or On. It limits transitions to 30 and stops everything that moves on its own |
| K61 | Owner's direction | System can show or hide each part. It shows the temperature of the GPU as Windows reports it. The temperature of the CPU only appears when the mainboard or a running HWiNFO shares it, because reading it directly needs a driver |
| K62 | Owner's direction | The Prayer page is a living picture: a sky in the colors of the hour, the sun or moon on its way past the prayers, a mosque, and a countdown in seconds. It follows the rules of K60 for frames and power saving |
| K63 | Owner's direction | A minimized player ignores its own volume slider. Zenlid opens its window for a moment, invisible, without a click target and without the keyboard, moves the slider and minimizes it again. The volume in Windows only bridges that moment, or stands in if the slider cannot be reached. A volume never rises later when the player is opened. This completes K46 |
| K64 | Owner's direction | New users get a tour in the notch: six short stops with the mascot, which can be skipped. It appears once, when there are no settings yet, also over a maximized window. The tray menu and Settings › About open it again. Some stops open the matching page of Settings |
| K65 | Owner's direction | The To-do page is done early. Tasks are typed in the notch, which only takes the keyboard after a click on that line and gives it back with Esc or a click elsewhere. Finished tasks move down and leave the next day. Due dates are left out |
| K66 | Owner's direction | A new installation starts with Agents, Music, Timer and System. Shelf, Weather, Prayer times and To-do wait in Settings › Tabs. Saved settings of existing users do not change |
| K67 | Owner's direction | The mascot looks like the logo: the same gradient, notch and closed eyes. The tour is animated throughout, and stands still with power saving or without Windows animations |
| K68 | Owner's direction | A new theme or accent color blends into the notch in 0.4 seconds, and spreads over Settings in a circle from the place that was clicked. **Contrast outline** also hides the shine on the edge of Glass |
| K69 | Owner's direction | `v0.1.0-beta.2` is published on GitHub as a prerelease. The open points of K53 still stand: no code signature, and trademark rights of the agent logos (K40) |
| K70 | Owner's direction | The Prayer page knows fasting: imsak, a countdown to iftar, the Hijri date and the next fast. People choose their own fasts, and Ramadan is on from the start. The date is calculated from the moon, by the MABIMS rule around Indonesia and by Umm al-Qura elsewhere, and can be moved by a day because authorities differ. Imsak is 10 minutes before Fajr around Indonesia and off elsewhere, unless the user chooses. It only shows on a day that someone fasts, and the day before. Fajr always shows, since it is a prayer |
| K71 | Owner's direction | `v0.1.0-beta.3` is published on GitHub as a prerelease, soon after beta 2 because of its Settings bug. The open points of K53 still stand |
| K72 | Owner's direction | The menu of a right click wears the theme of the notch, with icons and motion, also on the shelf and on the icon near the Windows clock. It takes the keyboard while it is open and gives it back. With high contrast or a screen reader, the menu of Windows takes its place, since that one can be read aloud |
| K73 | Owner's direction | `v0.1.0-beta.4` is published on GitHub as a prerelease. The open points of K53 still stand |
| K74 | Owner's direction | The installer lets people choose the folder at the first installation. Zenlid gets a folder of its own inside the chosen one, which has to be new or empty. An installed Zenlid is updated where it is, because the hooks of the agents name its folder; to move it, remove it first |
| K75 | Owner's direction | Settings asks its questions in a panel of its own instead of the box of Windows: before it connects the agents, before it removes the hooks, and when it closes with a value that cannot be saved. The buttons say what they do. With high contrast or a screen reader, the box of Windows stays |
| K76 | Owner's direction | `v0.1.0-beta.5` is published on GitHub as a prerelease. The open points of K53 still stand |
