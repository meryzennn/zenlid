# UX · Notch anatomy and behavior

[Home](../README.md) · [PRD section 4](../PRD-Zenlid.md) · [Visual tests](PENGUJIAN.md)

## Visual direction 1.6

Open [screens and sizes](../DESIGN.md) to review the components and previews.

The Agents tab holds the session cards of Claude, Codex, Antigravity and omp. Each agent has its own mark and color. Details for agents other than Claude contain only status and time, because the limits and tokens belong to the Claude account. This single tab replaces the old Claude tab. The [rotation rules](ANIMASI-KARTU.md) apply inside the card zone, including when the pointer presses a card in the middle of a transition. The [media rules](MUSIK-DAN-LIRIK.md) determine how covers, lyrics and fallbacks are shown. Three lines of lyrics appear below the controls once enabled. Gaps under 5 seconds are not shown, so that the next line is visible. The line being sung is in the middle, and its color follows the words from left to right. Songs without per-word timing use an even pace. Without Windows animations, the whole line lights up at once. A player that does not provide a duration within 8 seconds is labeled `No lyrics for this source`. Clicking another line moves the song there. Without timing, the mouse wheel scrolls the lyrics. The closed notch returns to the title when paused. The speech bubble icon to the right of the title turns lyrics on or off, the same as **Show lyrics** in Settings.

## One visual direction

Take three ideas from the references that were sent. The notch merges with the screen edge, Claude information is condensed into four columns, and panel navigation is always at the bottom. The white mockup explains the interaction sequence. Follow PRD 1.6 for tab placement. Use Zenlid's original ring as the activity marker.

| State | Size in DIP | Main content and actions |
| --- | --- | --- |
| Closed | 220 × 32 grid when idle, 440 × 32 when active, bottom radius 14 | Clock and status when idle; two zones when active. Hover for 200 ms or click |
| Notice | 480 × at least 72, bottom radius 22 | Title, context, tool name and hint. Clicking the body opens the source page |
| Open | 540 × content height up to 420, bottom radius 22 | Header and navigation stay in place. The middle content scrolls if needed |
| Hidden | No input area | Stop drawing. Keep sessions and deadlines |

**Layout example at a panel width of 540 DIP.** The proposed left and right padding of 18 DIP leaves 504 DIP. Four columns take 126 DIP each, including inner spacing. Place the dividers at x = 140, 266, 392. If text is long, shorten the number format first. Do not reduce the font below 12 DIP. Provide the full value through a tooltip.

## Placement and click targets

- Use the monitor rectangle in physical desktop coordinates. Calculate `scale = dpi / 96 × user_scale / 100`, `left = monitor_left + round((monitor_width - width_px) / 2)`. Calculate `top` from the top edge of the monitor, the user's offset and an extra 6 DIP for the pill. Negative coordinates are supported.
- Lock the top center anchor while the width changes. The top radius is zero in notch mode. Pill mode rounds all corners. Preserve the top edge of the screen when the spring overshoots. If the panel exceeds the monitor space, limit its size and enable internal scrolling.
- The closed notch uses two areas that do not overlap. Measure the card, status and count indicator first. The remaining space goes to the title, with an ellipsis at the end. With the primary button, click the left side to open Music or the right side to open Agents. The secondary button anywhere on the shape opens the menu.
- Icon targets are at least 28 × 28 DIP in the standard layout, as a proposal. Do not use the window's rectangular position as the only hit test. Transparent corners must pass clicks through to the app below.

## Content priority

| Area | Selection order |
| --- | --- |
| Left | Active audio → active timer → session alias if selected → clock. If audio and a timer are both active, the timer becomes a bottom line |
| Right | `Needs you` → active card with a valid meter or duration → idle summary |
| Panel | Oldest permission row → page header and content → fixed navigation |
| Notice | Permission → failed → threshold → finished → reset. The order after permission is a proposal |

While a permission is waiting, any available percentage can still be seen in the panel. If there is no agent data, keep the page with recovery guidance if the feature is active. If the user turns a module off, hide its tab and its worker. If all modules are off, leave the clock and access to Settings.

## Transition rules

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: Hover 200 ms or click
    Closed --> Notice: New notice
    Notice --> Open: Click body
    Notice --> Closed: Finished or expired
    Open --> Closed: Leave for 400 ms
    Open --> Notice: Leave while a permission is waiting
    Open --> Open: Notice arrives as a row
```

The closed notch also hides after 5 minutes without activity. The choices in Settings are Off, 1, 5 or 10 minutes. Playing music, working sessions, waiting requests and notices count as activity; a paused player and Pause mode do not. Touching the notch, opening the panel or opening the menu restarts the count. New activity brings the notch back with sound and a notice as usual. The way to open it temporarily is the same as in fullscreen.

Fullscreen on the primary monitor hides the notch immediately if the option is on. Hold the cursor for 200 ms in a 4 DIP high strip at the middle of the top edge, as wide as the idle notch, to open the panel without changing focus. The panel hides again after 400 ms outside the panel and that strip. An active drag or menu holds off closing. Screen off or suspend disables the reveal. On return, show permissions that are still relevant. Discard expired ordinary notices and do not replay old sounds.

1. Hover starts when the pointer enters the closed shape. Leaving before 200 ms cancels opening. A click immediately cancels the hover timer and opens the click target.
2. Leaving the panel starts a 400 ms delay. Re-entering, dragging a slider or an active menu cancels the countdown. After the drag ends, check the pointer position again.
   A change of scale or screen layout does not restart the countdown as long as the pointer position relative to the notch shape is still the same.
3. Ordinary notices expire after 6 seconds outside the hover area. Permission notices do not disappear because of the ordinary timer. Do not keep decision buttons after a request is no longer valid.
4. The window does not take focus. Esc works only if there is a legitimate local input path. Test clicking outside without intercepting clicks meant for other apps. If this is not yet reliable, use the 400 ms leave behavior and record the limitation.
5. A secondary click shows the menu with `Settings`, `Pause for 1 hour` and `Quit`. The proposal for Pause is to stop the display and sounds temporarily. Do not hold back requests on the host. Provide a discoverable Resume action before implementing it.

## Shared panel

| Region | Requirements |
| --- | --- |
| Left header | Page name. Leave room for the clock without collisions |
| Center header | Zenlid ring, local date and time following Windows |
| Right header | Audio indicator when active, click for Music |
| Content | Slides over 200 ms between pages, edge navigation buttons and mouse wheel |
| Bottom | Agents, Music, Timer, Shelf, Tasks, System, divider, Settings. Show only the features active in that version |

Scrolling a long list, the volume or a slider takes precedence over changing pages. Do not switch pages when a list reaches its end within the same gesture. Hover opens the last page that is still available. Data changes do not reset a scroll position that is still valid.

### Content and empty states

| Page | When available | When empty or failed |
| --- | --- | --- |
| Agents › Claude | Sessions and status, This session, 5-hour limit, Weekly limit, Today, other sessions and data age | `No active session`, `Limits unavailable` or login instructions according to the evidence |
| Music | 72 DIP cover, title, artist, app, timeline and supported controls | `Nothing playing`. If there is only sound from a recognized player or browser, show the app name without a fake timeline |
| Timer | Focus: ring, phase and sequence, today's count, round line, Pause or Resume, Skip, Reset. Countdown: ring, time left, end time, Pause or Resume, Reset | Focus: Start, Skip, and New round if a round is already in progress. Countdown: `Set a timer`, choices of 1, 5, 10 and 30 minutes, − and +, Start. The mode choice is shown only when nothing is running |
| Shelf | Files and Clipboard according to the version. Lost items are marked `Missing`. The panel opens by itself on this page when a file is dragged to the notch, and items moved out disappear from the shelf | `Drop files here` and an explanation that the original files stay in their initial location |
| Tasks | Number completed today, Add Task and the list | `No tasks yet`. Edit is disabled until an item is selected |
| System | CPU, RAM, GPU and Disk cards with a 60-second history. Click the GPU or Disk card to switch if there is more than one | Hide unavailable counters. Do not fill in a fictitious 0% |
| Weather | Temperature, conditions, high and low, the next six hours in local time, data age and source. When offline, the last data stays visible with an `Offline` mark | `Where are you?` or `Location is off in Windows` with a link to Settings, `Checking the weather…`, `Weather unavailable` |

### Settings

Use a separate native window with an icon sidebar, section titles and cards that group related rows. General, Display, Tabs, Agents, Claude Code, Other agents, Alerts, Music, Timer, Shelf, System and Weather are at the top; About is at the bottom. The Tabs page changes the order by dragging or with Alt+Up/Alt+Down. Show only categories that work. Keep units, values and validation messages. Save automatically, without a Save button. The monitor card explains that Zenlid follows the primary monitor; the diagram is not a monitor picker. Do not show paid badges or controls from versions that have not been built.

### Color, motion and accessibility

Use the color tokens from PRD section 4.6. Important text always comes with a number or label. Attach an accessible name to every icon and toggle state. Maintain readability in high contrast and when text scaling changes. Use Geist and JetBrains Mono, and tabular figures where available. When Windows animations are off, change geometry immediately, use only a 150 ms fade and use a static working indicator. Test the keyboard through Settings without installing a global keyboard hook.

**Visual review scenarios** use very long titles, two simultaneous requests, Unicode folders, a monitor change while the panel is open and a quota change from 69 to 90. Make sure that numbers do not shift, old content does not overwrite new content and the app below keeps receiving input.
