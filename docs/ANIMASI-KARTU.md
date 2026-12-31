# Card motion · One job in front, the others still visible

**Design proposal 1.6 · Times and distances are starting points for testing. The [HTML preview](../design/Zenlid-Prototype-v1.6.html) simulates the notch motion. Native rendering has not been tested.**

## 1. What the user sees

While three jobs are running, the notch stays attached to the top of the screen. The cover, sound indicator and song title are on the left. On the right are one full card, the edges of two cards behind it and the marker `1/3`. On each change, the front card moves down slightly, shrinks and returns to the back. The second card rises to the front plane. The music, clock, window size and click positions stay still.

| Example time | Left side | Front card | Order behind |
| --- | --- | --- | --- |
| 0.00 s | Cover and song title | `Codex · Working · 1/3` | Claude, Antigravity |
| 4.00–4.32 | Unchanged | Codex moves back, Claude moves forward | Antigravity rises one level |
| 4.32–8.32 | Unchanged | `Claude · 5h 62% · 2/3` | Antigravity, Codex |
| 8.32–8.64 | Unchanged | Claude moves back, Antigravity moves forward | Codex rises one level |
| 8.64–9.20 | Unchanged | `Antigravity · Background · 3/3` | Codex, Claude |
| 9.20 | Unchanged | Claude asks for permission. `Claude · Needs you` appears immediately | Rotation stops |
| 11.00 | Unchanged | The host confirms that activity continues. Claude returns to Working | A full reading delay starts, then back to the queue |

The example durations and quotas are synthetic. At narrow sizes, keep the short name, important status and count. Remove the duration, then the meter, then the title summary. Do not cover the cover art with a card. Long text uses an ellipsis.

## 2. Layout in DIP

- **Closed.** The current size is in [DESIGN.md](../DESIGN.md) (K38). Initial proposal: a fixed height of 32. At a width of 440, reserve 12 on the left and right, 228 for media, a 12 gap between zones and 176 for the card. The 22 × 22 cover is centered vertically. Limit the main card height to 22 so that the edges behind still fit. At 220 DIP, an example split is 10 + 76 + 8 + 116 + 10. Remove the title if needed. Measure the actual font before choosing a format.
- **Open.** The panel width is 540. Reserve 504 of content space. The main card is at most 504 × 82, with an additional 14 of stacking space below it. Show the provider name, verified host, project alias, status, duration and selected meter. The session list below stays stable. The four Claude statistics columns appear only when the Claude context is selected and its data is available.
- **Dense display.** For four or more sessions, draw at most three planes and a `+N` figure in the panel for the number beyond those three. The `i/n` indicator in the notch uses the stable list index and is not calculated from the on-screen layer order. Ten sessions do not need ten surfaces.
- **Identity.** Use original geometric icons and short names. The outer activity ring spins only for the `Working` session being shown; the agent mark stays still. Color adds an extra accent. Use orange for attention and red for failure. Every status has a text label. Provide an option to mask project names while sharing the screen.

## 3. Choreography over 320 ms

The following values apply to the panel. For the closed notch, reduce the vertical translation according to the table. Use local coordinates with y positive downward and the pivot at the center of the card. Only the front card shows full text. The other cards are dark planes with a thin edge to set them apart.

| Layer at rest | Scale | Panel Y | Notch Y | Plane opacity | Text |
| --- | --- | --- | --- | --- | --- |
| Front | 1.00 | 0 | 0 | 1.00 | Full |
| Second | 0.96 | +7 | +2 | 0.78 | Hidden |
| Third | 0.92 | +14 | +4 | 0.52 | Hidden |

| Range | Outgoing card A | Incoming card B | Other layers |
| --- | --- | --- | --- |
| 0–80 ms | Moves down 3 DIP in the panel or 1 DIP in the notch. Text fades to zero | Rises slightly and starts to grow | C stays behind |
| 80–144 ms | Plane shrinks to scale 0.94. Dim it as it crosses | Moves toward scale 0.98 | Swap the order when the text of both cards is invisible and the outgoing plane is covered |
| 144–256 ms | Moves to its destination at the back | Reaches scale 1 and y = 0. Start showing text after 160 ms | C moves to the second layer |
| 256–320 ms | Stays at the back | Text fully sharp, final position exactly on physical pixels | Remove temporary visuals and stop transition presents |

The forward direction follows the order `A, B, C → B, C, A`. With two cards, A ends directly at the second level. With more than three, A moves to the end of the virtual queue and D enters the third level. The backward direction uses the reverse order and lifts the last card from the back. Avoid swapping two blocks of text while both are still readable.

Use smooth interpolation based on monotonic time, for example an ease-in-out curve for translation and scale. DirectComposition can handle transforms and opacity on separate visuals. Render text with DirectWrite at the target resolution. Do not animate the HWND size to change cards. The notch spring uses a response of 0.42 seconds with different damping depending on the direction of change. Do not calculate movement from a frame count.

## 4. Card selection rules

1. **No jobs.** Show the last summary that is still valid, or the clock. There is no rotation. A single job uses one card without a rotation timer.
2. **Two or more.** Include one card per active parent session. Sort by the time first active, then by local ID as a tiebreaker. `Working` and `Background` join the queue. Tool events and quota updates do not reorder it. New cards enter at the back.
3. **Rotation.** The closed notch waits 4 seconds after the movement ends. The proposed choices are 2–10 seconds or Off. An open panel, hover, drag, menu or manual selection holds the rotation. Use small arrows specific to the stack to go forward and back. The wheel over the stack changes cards, and the wheel outside the stack follows the page rules.
4. **Attention.** A confirmed request comes before the pin and rotation. The first notice appears immediately, without waiting for the animation. Lock it until the host provides evidence of completion. If several are waiting, prioritize the oldest. An open Music panel stays on Music with an alert row at the top. Do not read out lyrics or switch tabs because of a permission.
5. **After a permission.** Restore the pin if it is still relevant. Without a pin, give the current card one full interval. If the source disappears, remove expired actions and show `Check host`. Do not send a decision.
6. **Interruption in the middle of a transition.** If B disappears before the layer swap, cancel back to A if it is still valid. If A disappears, finish toward B. If both disappear, choose the next valid card. If none remain, clear the display. Consecutive manual changes are merged toward the latest destination, starting from the current visual position.
7. **Clicking during movement.** On pointer down, freeze the destination and identity of the card that is still readable. If the text is currently blank, the click opens the Agents list without selecting a session. If the destination identity disappears before pointer up, do not activate the replacement card.
8. **Fullscreen and sleep.** Stop presents and the rotation timer. On return, reconcile the latest status, ignore missed rotations and wait one reading interval. Do not replay the old animation sequence.

### Large numbers of sessions

For N cards, the waiting time for one full round is around N × 4.32 seconds. Ten sessions can take around 43 seconds. For that reason, always provide a direct list and a shortcut to the oldest request. An urgent status must not depend on rotation.

## 5. Accessibility and proof

- If Windows animations are turned off, the proposed default is to stop automatic rotation. Manual changes use an immediate switch or a fade of at most 150 ms. Attention is still visible immediately. Avoid screen reader announcements on every cosmetic rotation.
- Compare the simulation at 60, 100 and 165 Hz. Test scales of 100/125/150%, the minimum width, one to ten sessions, and long titles. Record the actual frame interval when there is a moving image. The 30 fps activity ring is not a benchmark for card movement.
- Test requests arriving at 70, 140, 220 and 310 ms. The next frame must show attention with the correct identity, without a flash of the previous name. Test a pointer that presses A just as B is about to appear. It must not open the wrong session.
- Test the Music page during 20 changes. The cover position, playback time, controls and permitted lyric lines must not be affected by the rotation. When all sessions have finished and the music has stopped, there are no repeated frames without a data change.

The technical basis for experiments is available in [DirectComposition](https://learn.microsoft.com/en-us/windows/win32/directcomp/directcomposition-portal) and the [Windows animation setting](https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings.animationsenabled). All motion figures above are Zenlid proposals.
