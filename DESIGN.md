# Zenlid · Design guide 1.6

**Windows 11 x64 · 27 December 2026 · English-language interface**

When you work while listening to music, your eyes only need to follow one small area on the right. The album and song on the left do not shift along with it. When a job stops to ask for permission, its position, the app name and the action needed must be readable immediately.

[Open the local prototype](design/Zenlid-Prototype-v1.6.html) · [Open the 12 SVG screens](design/Zenlid-UI-v1.6.svg) · [JSON tokens](design/tokens.json) · [PRD](PRD-Zenlid.md)

## 1. Review the flow in one minute

1. Extract the package. Open the HTML in Edge or Chrome. No server, account, internet connection or audio is needed. Move the pointer away from the notch.
2. Watch the change from Codex → Claude → Antigravity, or press **Agen berikutnya** (Next agent). Check the title on the left. The starting position of its first letter must stay the same.
3. Choose **Simulasi izin** (Simulate permission) while a card is moving. The name Claude and the hint `Review in Claude` must replace the rotation. Press **Selesai di Claude** (Done in Claude) to imitate a host event that has already received the answer. Both buttons belong to the preview tool and give no decision to the agent.
4. Open the panel, choose one of the agent rows, then click the front card. Check how the data differs per agent. Try pinning and closing the panel. Simulate another request. After the notification ends, the pinned card returns.
5. Choose Spotify, then the lyrics icon. Compare it with **Lokal** (Local) and the same icon. Try turning off the cover in Settings and look at the player again.

### Prototype limits

The screen picker outside the notch switches scenes directly, including during the permission simulation. Pins and switches are kept in memory until the page is reloaded. The play button, timer, tasks and switches show visual changes on sample data. The player, charts and clock do not read data from the PC. The previous, next, volume, skip, reset, sidebar and file drop icons are illustrations only. The browser does not imitate focus, hit testing, fullscreen, Windows DPI, hover detection for opening the panel or the native window spring. Click to open, and use the close button or Esc to go back. The prototype uses a two-stage animation as a visual approximation.

## 2. Editable screens

Import the SVG for each screen into a vector editor such as Inkscape, Penpot or Figma. To change text, use an editor that preserves `text` elements. Some importers turn text into outlines. The reference fonts are Geist for text and JetBrains Mono for clocks, percentages and durations (K44); both are in `assets/fonts`. After importing, check the text widths and baselines again. The board contains `frame-<id>` groups for the title, background and screen, and `screen-<id>` groups for app components. The background image, Indonesian titles and screen numbers are presentation elements.

| Individual SVG | Size in DIP | What to review | Stage |
| --- | --- | --- | --- |
| [01 Closed](design/frames/01-closed.svg) | 600 × 38 | Cover, indicator, title, clock, agent with its limit, and weather. The SVG still uses a width of 440 without a clock | Already present (K38) |
| [02 Permission](design/frames/02-notice.svg) | 480 × 72 | Host name, session alias, tool and where to answer | v0.1 passive |
| [03 Agents](design/frames/03-agents.svg) | 540 × 304 | Pin, one card in front, two other sessions | v0.1 per tested adapter |
| [04 Claude details](design/frames/04-detail.svg) | 540 × 304 | Session tokens, account limits, reset and today's estimate | v0.1 conditional |
| [05 Music](design/frames/05-music.svg) | 540 × 280 | Sample cover, player identity, timeline, controls | v0.1 |
| [06 Lyrics](design/frames/06-lyrics.svg) | 540 × 280 | Three lines, active line highlight, local material | v0.5 |
| [07 Timer](design/frames/07-timer.svg) | 540 × 262 | Focus, Stopwatch and Timer choices, 5 × 7 dot digits, round buttons with a progress ring, session line and minute choices. The SVG still uses the old layout | Already present (K28, K31, K38) |
| [08 Shelf](design/frames/08-shelf.svg) | 540 × 262 | File drop area and an explanation of the original location. When filled: five items per screen, Clear all and a scroll marker | Already present (K29) |
| [09 Tasks](design/frames/09-tasks.svg) | 540 × 282 | Counter of tasks completed today and task checkmarks | v1.0 |
| [10 System](design/frames/10-system.svg) | 540 × 326 | CPU, memory, GPU and disk of the whole PC as rings and charts in their own colors, then network and PC uptime. A swap icon marks cards that can be clicked | Already present (K30) |
| Weather, no SVG | 540 × 340 | Sky color gradient with moving rain, snow, stars, fog or light dust, a condition image, large temperature, three details, six hours with a temperature curve. 7 days uses temperature range bars. Today, Tomorrow and 7 days choices. The data source is in Settings | Already present (K33, K38) |
| [11 Settings](design/frames/11-settings.svg) | 560 × 346 | Native implementation at 652 × 552 DIP with Win32 navigation, settings cards, and an outline preview in Display | v0.1, available features only |
| [12 No sessions](design/frames/12-empty.svg) | 540 × 234 | Connected state while waiting for work | v0.1 |

## 3. Components and size limits

| Component | Specification | When space is limited |
| --- | --- | --- |
| Shape | Flat top, shoulders curving outward by 10, bottom radius 14 closed and 22 open. Pill mode sits 6 DIP lower | Lock to the top center point of the monitor. Do not move between monitors without a reason |
| Notch up to 600 × 38 | The clock stands between the two sides, not at the center of the screen. Media, timer, or date/project name on the left. On the right, edge-aligned: agent icon, name, window and percentage packed in sequence (`Claude 5h 12%`), then a divider and the weather. The agent icon is 14.5 with a ring of radius 9, which exists only while the agent is working. Without sessions, the right side holds the weather or `Idle`. Multiple sessions use a card stack, and the weather stays to its right. Content is chosen in Settings › Display. Each side is only as wide as its content, with a distance of 11 to the divider (K47). The song title gets 130 DIP and then an ellipsis, or another choice in Appearance; lyrics always get 172. When content changes, the clock and the right side glide to their new places within 320 ms together with the edge | When idle: date, clock, then temperature or status, around 264. The minimum of 140 × 34 holds the clock and the ring while an agent is working. The agent name disappears first if it does not fit alongside the weather, because its icon is enough. The song title is truncated |
| Stack | Three layers maximum. Cards are 176 × 22 closed or 504 × 82 in the panel. The planes behind contain no text | More than three sessions still have a direct list. Show a stable index and the total |
| Panel | Width 540, height follows the content up to 420, main padding 18. Four columns, each 126 wide | Use compact formats and tooltips. At high text scaling, rearrange to 2 × 2 and allow the content to scroll |
| Transport | Covers of 22 and 72, whole objects with no overlapping elements, pointer targets of at least 28 × 28 | Generic icon while the thumbnail is not ready. Remove unsupported controls |
| Bottom tabs | Container height 36. Agents, Music, Timer, Shelf, Tasks, System, divider, Settings | Available tabs only. Keep Settings accessible |
| Permission | Service name and what it needs on line 1, alias and tool on line 2, action on the right | Add height if needed. Do not show sensitive arguments |

Sizes on the design grid are in DIP. The live display uses 80% of the grid at a notch size of 100%; the default size of 125% shows the full grid. Windows DPI is still applied separately. When there is no active player or session, use the 220 × 32 grid for the clock and a compact status. Measure glyphs before deciding on an ellipsis. The Settings window takes focus, while the notch stays passive. Cost figures prefixed with ≈ only illustrate an estimate at API rates. Percentages mean used, and remaining amounts are labeled `left`. When a meter is not supported, use `—` with a reason or remove the irrelevant column.

## 4. Style, status and accessibility

| Role | Token or value | Rule |
| --- | --- | --- |
| Background / card / selection | `#000000` / `#171719` / `#2B2B2B` | No desktop surface blur. 1 DIP lines only on dividers that need them |
| Notch outline | `#77777D` | 1 DIP line, can be turned off by the user when not needed; system colors win in high contrast |
| Primary / secondary text | `#FFFFFF` / `#A3A3A3` | Body 12–14, titles 16–20 semibold, main figures 18–36, tabular figures |
| Agents | Codex `#89C7FF`, Claude `#FF9F45`, Antigravity `#C29DFF` | Original geometric icons. The app name is still shown |
| User-selected accent | `#FF9F45`, `#5AA9FF`, `#5FD38A`, `#FF7AB2`, `#A78BFA`, `#D8DBE2` | Ring, Claude while working, limits that are still safe in the closed notch, reset time, pin and selections in Settings. Never used for warnings |
| Theme (K56) | black → white of the scale: Graphite `#1C1D21`, Midnight `#0A1330`, Forest `#0A2018`, Plum `#230F2E`, Light `#F6F6F9` → `#15151B` | Every gray moves onto the scale of the theme. Colors with a meaning stay, and Light makes them 24% darker. Glass keeps the black scale and turns dark grays into white washes |
| Attention / failed | `#FF9F45` / `#FF5A4F` | The `Needs you` or `Failed` label stays readable without color |
| Music / timer / shelf | `#FF6B8A` / `#9B7BFF` / `#FFC24B` | Accents for the active tab and related controls |
| Tasks / system | `#5FD38A` / `#4FD1C5` | Charts come with numbers and units |

The keyboard tab order follows the visual reading order. Provide control names and pin and switch states for UI Automation, a focus indicator, and a path that can be used from Settings. Test for contrast of ≥ 4.5:1 on normal text and ≥ 3:1 on important controls. System colors override the palette in high contrast mode. Avoid screen reader announcements on periodic rotation.

## 5. Critical behavior for implementation

- **Priority**: the notch is hidden while an app is maximized or fullscreen unless it is opened temporarily by hovering at the middle of the top edge. When hidden because of idling or a maximized app, a notification opens the notch for 10 seconds before the closing animation. Fullscreen, including borderless games, is not opened by notifications. The oldest request comes before the pin, the user's choice, rotation and the clock. Visibility changes neither reject nor approve a request.
- **Motion** gives a full 4 seconds of reading, then a 320 ms transition. The front card moves down, shrinks and fades. Swap the order when the text disappears at around 144 ms. The next card rises. See the [motion specification](docs/ANIMASI-KARTU.md).
- **The `Limits` button** is in the Agents header, 80 × 25 at x 392–472, and changes to `Sessions` while the quota list is open. Without sessions, the quota list appears on its own without the button.
- **The mascot** (K57) shows one mood at a time and always stays inside the notch. It moves at up to 30 frames per second while a panel or banner is open and stands still in the closed notch. Its own colors do not follow the theme.
- **While the panel is open**, stop the rotation. Incoming notices sit above the content without changing the selected page. Shape motion uses a spring of 0.42/0.74 when growing and 0.42/0.88 when shrinking, which differs from the card motion. When an active source ends, the notch shrinks to the width of the remaining content with the same spring. Before being hidden, the notch shrinks to its closed shape and then slides into the top edge. When an app starts to cover the screen, the notch stays for 0.5 seconds, then the 128 × 58 mascot appears, closes its eyes, and the notch slides into the top edge 1.6 seconds later (K48). Without the mascot the delay is 1.2 seconds. A notification that opened the notch above a maximized app still disappears instantly on entering fullscreen. When it appears again, the notch grows from the top edge with the growing spring. Hover opens after 200 ms, and it closes 400 ms after leaving. Settings fades in while rising 22 DIP within 260 ms and fades out within 140 ms; page content rises 12 DIP while fading in over 170 ms as a single image, so that all controls move together. Turn off motion automatically when Windows asks for reduced motion.
- **The notch outline** uses a 1 DIP `#77777D` line, is on by default, and can be turned off in Display. The renderer draws the contour at fractional pixel positions during transitions. The input region still follows the shape and leaves room for edge antialiasing. The renderer does not read the wallpaper; high contrast mode always uses the system text color.
- **When a source disconnects**, remove old actions and show `Check host` for unconfirmed requests. Distinguish `Not connected` from `No active sessions`. A status without a meter is still useful.
- **Music controls** place the volume icon and slider before Shuffle, in line with the transport and Lyrics. The slider appears on hover and stays visible while being dragged down to 0% or up to 100%. The panel reserves line space only when lyrics are available; the offset is set in Settings → Music. Synced lyrics go back to following the active line 5 seconds after the last scroll. Lyrics without timestamps do not scroll automatically.
- **When the music changes**, clear the old cover, lyrics and progress. Ignore asynchronous results from the previous generation. Do not search the internet for a replacement cover. [Media details](docs/MUSIK-DAN-LIRIK.md).

## 6. Tests before approving the design

Run the [synthetic scenarios](fixtures/scenarios.json) and [X01–X12](docs/PENGUJIAN.md). Test 100, 125 and 150%, 60, 100 and 165 Hz monitors, 0/1/3/10 sessions, long titles, clicks in the middle of a transition, two simultaneous requests and a corrupt cover. Over 20 rotations, the media position must shift by 0 DIP as a result of agent changes. Make sure no animation is left running at rest. Use the [performance protocol](docs/PERFORMA.md) only on Windows builds.
