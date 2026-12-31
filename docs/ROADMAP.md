# Roadmap and version scope

[Home](../README.md) · [PRD](../PRD-Zenlid.md) · [Test list](PENGUJIAN.md)

v0.1 development (A1–A7) runs alongside the Phase 0 proof according to [K21](KEPUTUSAN.md). Work on the parts that are ready while waiting for user evidence. The number 1.6 refers to the document revision, not the app version.

## Phase 0 · Prove the main risks

The full order and per-task criteria are in the [Phase 0 guide](FASE-0.md). After P0-01, the P0-02/03 data path and the P0-04/05 visuals can be tested separately. They meet at P0-06.

**The Phase 0 exit criteria** cover quota that can be read without accessing credentials, proven terminal and local Desktop hooks, smooth adaptive animation on a 165 Hz monitor, and a private working set below 30 MB after one hour idle. Record CPU, the difference from [O01](PERFORMA.md) and the suitability of the data sources. The owner reviews the results before release.

## Research 1.5 · Assessment per host

| Proposed order | Outcome sought | Evidence before it is offered |
| --- | --- | --- |
| X1 | Parent session identity and synthetic rotation | X01–X04 |
| X2 | Claude and Codex CLI, then native Desktop. Codex CLI status is already done (K37); Desktop has not been tested | X05–X06 and tests per build |
| X3 | Antigravity App, CLI and IDE. The hook is already done (K37); not yet tested in the app itself | X07–X08 |
| X4 | Artwork, source separation and lyrics timing | X09–X11 |
| X5 | Combined use and expansion to Gemini CLI or Copilot CLI | X12 and a contract review per host |

Use the [additional matrix](PENGUJIAN.md). The research can be reviewed from Phase 0 onward. Each adapter stays disabled until approved and tested. There is no commitment to launch all integrations in v0.1.

## v0.1 · Agents and Music

| ID | Deliverable | Depends on | Minimum evidence |
| --- | --- | --- | --- |
| A1 | Normalization of limits, cache, resets and thresholds | P0-02 | D01–D03 |
| A2 | Sessions, notifications, queue and duration | P0-03 | H01–H04 |
| A3 | JSONL reading, aggregation and cost estimation | Verified samples | D04–D05 |
| A4 | Agent setup with one-time consent, hook removal and recovery | Host compatibility results | C01–C03 |
| A5 | Agents panel with Claude details, Music and navigation | A1–A3, P0-05 | U01–U05, M01–M02 |
| A6 | Settings, monitors and full screen | A4–A5, toolkit choice | W01–W03 |
| A7 | Daily use test | A1–A6 | B01–B03 and 14 days of notes |

Ship test versions only with working pages. The exit targets follow the PRD: numbers match the source, the B01–B03 thresholds are met and the owner uses it for 14 days without a crash. Demo animations are not evidence of integration.

## v0.5 · Daily features

| ID | Deliverable | Conditions before it is shown |
| --- | --- | --- |
| B1 | Lyrics. Already done early at the owner's direction (K35) | Per-song correction and a 7-line focus view are available; M03 with 10 songs is still not finished |
| B2 | Pomodoro, countdown and stopwatch. Already done early at the owner's direction (K28, K31) | Resume recovery tested synthetically; physical F01 is still waiting for the owner |
| B3 | Shelf. The file shelf is already done early at the owner's direction (K29) | OLE drop rejects empty results; F02 in the browser, Discord and VS Code is still pending |
| B4 | System. Already done early at the owner's direction (K30) | Sampling while visible is proven; F03 comparison with Task Manager, two GPUs and a GPU without counters is still waiting for devices |
| B5 | Weather. Already done early at the owner's direction (K33) | Offline/cache and the disabled feature are tested; denied location permission and the 30-minute refresh are still pending |
| B6 | Optional permission decisions | Passive preview and per-session correlation stay; H05–H06 for direct decisions are still gated to v0.5 |
| B7 | Feature settings and tab order. Already done early at the owner's direction (K34) | Disabled features do no background work |

The idle budget still applies with all features active. The decision feature stays off if the flow back to the host is not yet proven. Postponing a feature that is an exit criterion needs the owner's decision.

## v1.0 · Completeness and distribution

- [ ] Add a clipboard with protected storage, HUD, privacy indicators and accessibility. Prayer times (K55), themes (K56) and Tasks (K65) are already done early at the owner's direction. Run F05–F07.
- [ ] Evaluate package identity and Windows notification permission. Record it if postponed according to the PRD.
- [ ] The MIT license is already chosen (K36). Decide on the distribution model, certificate and support. Check attribution for all assets and dependencies.
- [ ] Test per-user installation, updates, rollback and uninstall on two PCs. The installer and automatic updates already exist (K51, K52) and passed isolated tests on one PC. Run R01–R03, including the 24-hour test.
- [ ] Produce the installer, ZIP and SHA-256 hashes from the same build through `tools/package.ps1`; the script already exists, publishing does not yet. Include changes, known limitations and recovery steps.

Postpone OCR, exchange rates, calendar, translation and drinking reminders until after v1.0. The mascot is already done early at the owner's direction (K48). Assess Codex and Antigravity readiness per host after the initial proof.

## Definition of done for every task

Normal behavior and failure conditions are tested. The relevant automated checks pass. Manual evidence includes the version, configuration and results. There is no personal data in fixtures or logs. If product behavior changes, update the PRD, related documents and the decision log in the same change.
