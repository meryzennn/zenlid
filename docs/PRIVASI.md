# Privacy and security

[Home](../README.md)

This document defines implementation requirements. Every public privacy claim must be checked against the release build.

## Minimum data

| Information | Use | Storage and deletion |
| --- | --- | --- |
| Quota and reset | Display and thresholds | Cache of the last meters in `limits.json`. Discard when the profile changes or the user deletes data |
| Session metadata | Status, duration and folder | In memory during the session. Delete on SessionEnd |
| Local transcripts | Only the allowed statistics fields | Does not copy transcripts. Temporary aggregate index. Do not record prompts or tool output |
| Claude settings | Connect and Disconnect from v0.1 | At most three local backups with access protection equal to the original file. Do not attach them to reports |
| Media | Local control through Windows | Temporary covers. Only for legitimate sources and an explicit choice. Cache of at most 20 MB if the storage rights are clear |
| Shelf | Shows file references | Stores local locations. Remove and Clear do not delete the source |
| Clipboard | The last 20 copied texts and file lists on the Shelf page. Off by default | Kept in `clipboard.dat`, encrypted with DPAPI for the Windows account, and never sent. Copies marked `ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore` or with `CanIncludeInClipboardHistory` set to 0 are not read. Turning it or the Shelf off deletes the file. Other programs of the same Windows account can decrypt it |
| Lyrics | Text of the song that is playing. Off by default | The title, artist, album and duration are sent to LRCLIB.net once per song, up to five requests if the name needs to be retried. Applies to all players, including Spotify and browsers. The results are only in memory |
| Codex, Antigravity, omp | Session status after the user presses Connect | The helper reads the hook payload from the agent, then forwards only the event name, session ID, last folder name and known tool type. Prompts, answers and commands are discarded in the helper and not written. There are no network requests. The omp extension itself does not send prompts to the helper |
| Codex and Antigravity usage | Tokens of today, the last 7 days and a session | Codex answers through its own app server, which asks its service. For Antigravity, Zenlid opens the local conversation databases read-only and keeps only counts, times and response IDs in memory. The text of a conversation is not read into the result, stored or sent |
| To-do | The tasks that the user types | In `todo.json` on the PC, never sent. Finished tasks are removed the next day |
| Volume, Caps Lock and battery | Shown in the notch when they change. On by default, and can be turned off in Settings › Alerts | After any input, Zenlid reads the state of Caps Lock. It reads no other key, installs no keyboard hook, and stores and sends nothing. Windows tells when the charge or the charger changes |
| Volume of each app | The volume of the default output and of each app that plays, with its name and icon. On by default, and off with the Control Center | Read from Windows only while the page is open, kept in memory, and never stored or sent. Zenlid does not listen to the sound |
| Control Center | Whether Wi-Fi and Bluetooth are on, dark mode, and the brightness of the displays. On by default. Turn it off in Settings › Tabs | Read from Windows only while the page is open, kept in memory, and never stored or sent. They change only after a click, a drag or the wheel. Zenlid does not read the names of networks or devices |
| Screenshots | A picture of a screen, an area or all screens. None is taken without the user | Taken only after a click on the Screenshots page or the shortcut that the user chose, and saved as PNG in `Pictures\Zenlid` or the folder that the user chose. Zenlid never sends or deletes them. Each one is also put on the clipboard, which the user can turn off. Other programs can read the clipboard, and Windows can keep or sync it if its own clipboard history is on. For the shortcut, Windows reports that one combination and no other key. A folder on a network, or one that OneDrive backs up, leaves the PC through Windows. Choosing an area or a display shows a still picture that is only in memory |
| Prayer times and fasting | The five times, imsak, the Hijri date and a reminder. Off by default | Calculated on the PC. Only a city search goes to Open-Meteo.com. The chosen city and coordinates are in the configuration |
| Weather | Forecast for the chosen location. Shown by default, but there is no request before a location is chosen | Coordinates rounded to two decimals are sent to Open-Meteo.com twice per hour. City search text is sent to the same service. The last forecast is in `weather.json`, deleted when weather is turned off. The chosen city and coordinates are in the configuration |
| Updates | The list of Zenlid releases, then the installer of the new version | Once a day to api.github.com and github.com, on by default and can be turned off. Only the Zenlid name and version are sent, as the user agent. The installer is stored in `%LOCALAPPDATA%\Zenlid\update` and deleted if its hash is wrong |
| Clipboard v1.0 | Optional local history | At most 20 items, per-user DPAPI, respect exclusion markers and provide Clear |
| Diagnostics | Failure category, version and duration | Three files of at most 1 MB per file. No automatic sending |

Do not open credential files, Credential Manager, cookies or token variables. Do not print the whole environment, CLI streams, hook stdin, prompts, tool arguments, song titles, coordinates, account IDs or personal file locations. Use sample data for screenshots and issue reports.

## Trust boundaries

- Run the official CLI through the absolute path of the chosen executable. Arguments are fixed and separate, without a shell. Do not run text from quotas or hooks. Reject invalid locations and do not automatically run files from the Shelf folder.
- Restrict the named pipe to the user's SID with an explicit descriptor and reject remote clients. A SID-based name alone does not prove identity. Treat other processes in the same account as input sources that need validation. If the receiver's identity cannot be trusted, do not send sensitive data or decisions.
- Validate size, version, types and control characters. Show plain text. If removing characters could change the meaning of a command, show a warning and direct the user to the host. Do not approve a truncated representation.
- Limit transcript reading to the allowed locations in the active profile. Validate the final location, including when there is a reparse point. If it fails, hide the session statistics. Do not browse to other locations.
- Temporary files and backups contain configuration that may be sensitive. Restrict access, do not put them in the repo and do not restore a backup without verifying the latest changes.

## Network

Zenlid does not need inbound ports or telemetry. A `/usage` request can cause the official CLI to access Claude services. Show this when the integration is enabled. For LRCLIB, explain that the title, artist, album and duration are sent before activation. For weather, explain that the city or coordinates are sent to Open-Meteo. Automatic location requires permission. GitHub updates can be turned off. Do not include Claude input in requests to other services.

## Multiple agents and media

Use a different profile context for each adapter. Do not read auth.json, copy keys, scan the text of conversations or record the screen. A screenshot is the only picture that Zenlid takes, and only when the user asks for it. Glass lets Windows blur what is behind the notch; Zenlid never receives that picture. Discard prompts, model answers, tool arguments and personal identities at the receiving boundary. Every quota request through a CLI or App Server can trigger network traffic from that application. Explain this before opt-in. Do not access an account just to discover the host type.

The owner allows lyrics search for songs from Spotify (K35). Songs without an artist or duration are not searched. Avoid a permanent cover cache and separate player data from agent events.

## Permission decisions for Claude v0.5 only

Phase 0 and v0.1 only observe. Decision mode must be off by default. The following requirements apply before decisions in the notch are available.

1. Only synchronous handlers for supported interactive requests. Separate them from ordinary observation. Create a single-use local identity per request connection. Link the UI to the session, generation, complete content and deadline.
2. When there are two requests, show the oldest. A click applies only to the visible item. When the item changes, repeat the 500 ms delay and the readability check. Do not carry over clicks or focus.
3. Do not show Allow if the command is incomplete, contains sensitive information, has changed, is not supported, or the host status is doubtful. If scrolling is needed, wait until the last part is visible. There is no Allow All.
4. On timeout, cancellation, a lost connection, the host answering first, the app stopping or a hidden screen, disable the controls and ignore late answers. Do not issue automatic decisions. The host runs its own permission rules.
5. If correlation, cancellation or the return path cannot be proven on a host, keep notification mode on that host.

## Before distribution

Check that fixtures, ZIP packages, logs and screenshots are free of personal information. Test Disconnect, uninstall, update cancellation and local data deletion on a test profile. Provide a choice that distinguishes application data from files that belong to the user. Review the licenses of dependencies and assets and the terms of external services.
