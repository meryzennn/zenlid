# Zenlid for Claude Code

@AGENTS.md

If the import is not active, read [AGENTS.md](AGENTS.md) first. The project rules are maintained there.

## Where to start for each task

- For new evidence, read [Phase 0](docs/FASE-0.md) and the [actual results](docs/temuan.md). Start with the earliest task that is unfinished and relevant to the request.
- For Claude data, read the [contract](docs/KONTRAK-DATA.md) and the [privacy notes](docs/PRIVASI.md). Keep the process that runs the developer agent apart from the Claude session under test. Do not register hooks in the developer's session.
- For windows, read the [architecture](docs/ARSITEKTUR.md) and the [UX notes](docs/UX.md). Use sample data until the data sources have been tested.

Do not run probes repeatedly as part of development startup, unit tests or builds. The helper ignores every event marked `ZENLID_PROBE=1`. If the Desktop test profile has not been confirmed, continue with fixtures and record the Desktop test as pending.

## Research 1.6

The stdout rules of the Claude helper apply to Claude only. Check the [agent research](docs/RISET-AGEN.md) before you design another adapter. Use synthetic samples for [cards](docs/ANIMASI-KARTU.md) and [media](docs/MUSIK-DAN-LIRIK.md). Permission to do research is not permission to change accounts or to run real tests.

## Design reference

[DESIGN.md](DESIGN.md) and the [tokens](design/tokens.json) define the appearance. The HTML prototype is for review only. Keep the native renderer. Tell the initial budgets B01–B03 apart from the optimization targets O01–O06 in the [measurement protocol](docs/PERFORMA.md).
