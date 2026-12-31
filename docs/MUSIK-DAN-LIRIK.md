# Music · Spotify cover and synced lyrics

**Research draft 1.6 · 27 December 2026 · No real songs, covers or lyrics retrieved**

## 1. Decisions for Zenlid

| Need | Design choice | Availability limits |
| --- | --- | --- |
| Cover while Spotify is active on the PC | Use the thumbnail published by the Windows media session | Test Spotify desktop on Windows 11. Album art can be empty or late |
| Controls, progress, title and artist | Use the capabilities of the active media session | Browser integration may identify only the browser. Do not guess the source app |
| Lyrics for Spotify playback | Show the hint `View lyrics in Spotify`. Open the app only if an official destination can be verified | Lyrics are not guaranteed for every song. Lyrics from other services inside the Spotify notch are held back until the rights and integration terms are clear |
| Lyrics in Zenlid | Prefer the user's own LRC files for permitted players and material. Review licensed services for wider use | Do not offer external sync for sessions that do not yet qualify |
| Candidate lyrics metadata service | LRCLIB can be researched for material and integrations that allow it | Endpoint access and the right to display or store lyrics are different questions |

**Answer for the main scenario.** While Spotify desktop is playing and Codex and Claude are working, keep the cover and the song information on the left. Only the cards on the right move. When Music is open, the cover grows, the progress keeps following the player and agent permissions arrive as a top row. If the user wants to read Spotify lyrics, direct them to the official feature until lyrics integration inside Zenlid has a clear basis.

## 2. Local path through Windows

[Session Manager](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) provides the list of sessions and the session chosen by the system. The [session object](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession) provides metadata, controls, playback changes and the timeline. The [thumbnail](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties.thumbnail) is an image stream reference, so Zenlid does not have to look for images on the web.

1. Request access to Session Manager. Verify whether `globalMediaControl` is needed for the actual form of distribution. If it fails, show `Media unavailable` and keep Agents running.
2. Respect a manual player choice that is still valid. If there is none, choose the Playing session selected by Windows, then the last relevant Playing session. Keep the player when a song is paused as long as there is no active replacement. `SourceAppUserModelId` is an app hint, not a unique tab ID.
3. Watch `SessionsChanged` and `CurrentSessionChanged`. Remove old listeners before switching. Watch `MediaPropertiesChanged`, `PlaybackInfoChanged` and `TimelinePropertiesChanged` on the selected session.
4. Get metadata via `TryGetMediaPropertiesAsync`. Build a temporary local identity from the session instance, generation number, title, artist, album and duration if known. A small change in duration alone does not always mean a new song. Do not write it to the log.
5. Read the thumbnail stream asynchronously, and limit its size and dimensions before any large allocation. [Windows Imaging Component](https://learn.microsoft.com/en-us/windows/win32/wic/-wic-about-windows-imaging-codec) is a candidate decoder. Downscale to the DIP × DPI target currently in use. Hand the result to the renderer on the UI thread.
6. Accept the result only if the session and generation are still identical. On a real song change, release the old lyrics text, old progress and old cover immediately. Show the music icon while waiting. If the host temporarily provides the old image with the new title, do one limited re-read before trusting a doubtful image. The same cover can be valid for two songs from one album.
7. If the result is empty, corrupt or too large, keep the icon. Do not look for an alternative cover on the web. Cancel all old work when the source closes. Testing v0.1 does not require the Spotify Web API or Spotify credentials.

### Layout and cost

Small cover 22 × 22 DIP, panel 72 × 72 DIP. Show the whole image at its original ratio. Do not place text, the Zenlid icon or controls over the cover. Keep the image still when agents switch. When the song changes, the proposal is a 120 ms fade-in if motion is allowed. The transition must not imply that the old cover belongs to the new song.

At 150%, a 72 DIP image becomes 108 × 108 pixels. One BGRA bitmap with 8 bits per channel needs 46,656 bytes for pixels, before padding and additional resources. Process RAM needs to be measured separately. Use one shared bitmap for both sizes if possible, plus one temporary buffer while loading. Do not store album art permanently by default.

## 3. Spotify limits and lyrics sources

**Owner's decision (K35).** LRCLIB lyrics also apply to Spotify and browsers. This section still records the risks that need review before wide distribution.

The [Spotify Developer Policy](https://developer.spotify.com/policy) applies to use of the Spotify Platform. Section II.4 covers attribution and content links. Section III.5 restricts integration with content from other services, including lyrics. Section III.6 covers synchronization with visual media. The [design guidelines](https://developer.spotify.com/documentation/design) describe artwork integrity and source identity. Review all the terms before adding the SDK or Web API. Separating out the Windows path only explains the technical origin of the data. It does not automatically grant permission to use the content.

[Spotify support](https://support.spotify.com/us/article/lyrics/) describes lyrics in the Spotify app and how availability varies. The public references reviewed do not establish a Spotify lyrics API for Zenlid. Do not access internal endpoints, cookies, private views or audio recordings. Do not send Spotify metadata to LRCLIB to match lyrics. If the source of a browser session cannot be determined, turn off external lyrics requests for that session.

**Criteria before enabling Spotify lyrics in the notch.** Confirm permission for the integration model, text and synchronization rights, territory, attribution, caching, commercial use where applicable and the revocation mechanism. If any of these is unclear, keep the pointer to Spotify. Do not promise a deep link straight to the lyrics page without official support.

## 4. Zenlid lyrics mode for sources that qualify

**Option A, local.** The user chooses an LRC or text file that they have the right to display, for permitted local media. Link the choice to a recording identity confirmed by the user. Do not scan the whole disk. Use self-made text fixtures when testing. For text without timestamps, show free scrolling.

**Option B, an approved service.** The [LRCLIB documentation](https://lrclib.net/docs.txt) describes identification by title and artist, with album and duration as supporting signals. A duration difference of up to two seconds helps matching but does not guarantee the right version. Check the [terms](https://lrclib.net/terms), the applicable API conditions and the rights to the material before distribution. The 20 MB cache limit in the old design applies only if storage is permitted. Without certainty, use local mode.

- Online features must be off at installation. Before activation, explain to the user which metadata will leave the device and who receives it. Do not include project names, other apps, agent IDs, local paths or account data.
- If permitted, match the original title version first. Keep distinguishing markers such as Live, Remix, Acoustic or a language version. If more than one recording is plausible, ask the user to choose or show `No reliable match`. Do not bind text to an ambiguous recording.
- Distinguish `syncedLyrics`, `plainLyrics`, `instrumental` and empty data. Check the response status and type. Respect `Retry-After` for 429/503. One search per relevant generation. Cancel when the user changes songs or disables the feature.
- For testing, synthetic lines labeled A, B and C at seconds 1, 3 and 5 are enough. Do not include copyrighted lyrics, song excerpts or user data in the repo.

### Timing accuracy

Read the status, title and position from a newly requested session. An old session object and its notices can lag by 10 seconds in some players, so a notice only triggers a re-read.

The [Windows timeline](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties) states that the position applies at `LastUpdatedTime`. Use that source time when measuring the age of a sample, then a monotonic clock during playback. Avoid counting latency twice.

| Event | Rule |
| --- | --- |
| Playing sample received | Estimate the position at receipt from the source position plus a plausible sample age times the rate. Create a new monotonic anchor |
| Playing without a new event | Position = anchor + monotonic time since the anchor × rate. Clamp to the valid range |
| Pause or Stop | Freeze the position or reset it according to the host status. Cancel the line change timer |
| Seek, rate change, resume or sleep | Create a new anchor. After a seek, find the matching line directly, without scrolling through every skipped line |
| Timeline missing, too old or invalid | Show plain text if available. Hide the highlight and seek when they cannot be trusted |
| LRC offset and user correction | Normalize the sign of the source offset once. Define a positive user correction as delaying the highlight. Choose the last line with an effective time ≤ position |
| Timestamp boundaries | There is no highlight before the first line. An empty line clears the highlight. Group simultaneous lines in a stable way |

In a synthetic test example, position 2.0 seconds was reported 0.2 seconds ago at a speed of 1.5×. The estimate at receipt is 2.3 seconds. After an additional 0.6 seconds, the position becomes 3.2 seconds. The line at second 3 is active. With a correction of +0.5 seconds, that line becomes active only at 3.5 seconds. During a pause the position does not change.

### Presentation

Choose three or seven lines in **Settings › Music**. The choice stays in effect when the song changes. Set **Default offset (ms)** on the same page: a negative value moves the highlight earlier, a positive value delays it. Per-recording corrections that are already saved still apply. Synced lines move and fade when they change; the start of the highlight still follows the timestamp without waiting for the animation. Clicking a line requests a seek only if the player supports it and the position is valid. Text without timestamps has no time reference, so it cannot be highlighted or synced.

### Comparison of notch apps · 29 December 2026

Read from each app's documentation, without installing the apps and without retrieving lyrics.

| App | Lyrics source | Display |
| --- | --- | --- |
| [Nusa](https://nusalabs.app/help/) | LRCLIB, for all players in the Windows media overlay including Spotify | Not detailed on the help page |
| [boring.notch](https://github.com/TheBoredTeam/boring.notch) (macOS) | Apple Music, then LRCLIB | Active line in the panel; a [separate lyrics view](https://github.com/TheBoredTeam/boring.notch/pull/1730) was once proposed |
| [yata](https://github.com/akaneni/yata) | LRCLIB, only artist, title and duration are sent, stored locally, can be turned off | Three lines in the panel, click a line to jump, one line in the closed notch |
| [Isola](https://github.com/Scriptily/isola-notch) | LRCLIB, only if the song matches exactly | Lines on hover, word-by-word highlight |
| [lyric-notch](https://github.com/Shahmeerdv/lyric-notch) | LRCLIB from the Windows media session, Spotify only | Active line in the notch, three lines on hover |

The shared pattern: title, artist and duration are read from the Windows media session without a player login, matched against LRCLIB, then the LRC lines follow the song position. LRCLIB asks for a `User-Agent` that names the app, for `Retry-After` to be respected, and matches duration within ±2 seconds. Other apps use this pattern for Spotify too; that is not proof that its terms allow it.

## 5. Testing without personal data

Test Spotify desktop and two browser tabs, an A → B → C change with cover B arriving last, two songs from one album, ads, podcasts, offline, pause, seeking backward, 1.5× speed, sleep and two monitors with different DPI. Make sure there are no lyrics requests for Spotify or ambiguous sources. Measure the time of metadata and cover changes separately. The initial targets are title < 1 second and fallback < 2 seconds after the source disappears. Record publication delays by the player. For permitted lyrics, the target highlight deviation is ≤ 200 ms on samples that have a valid reference.

## 1.6 preview

The [Music](../design/frames/05-music.svg) screen shows original synthetic artwork as if a thumbnail were available. [Local lyrics](../design/frames/06-lyrics.svg) shows a different media source. In the [prototype](../design/Zenlid-Prototype-v1.6.html), choose a source and then the lyrics icon to compare the alternatives. There is no player integration or content retrieval.
