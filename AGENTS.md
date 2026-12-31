# Working instructions for Zenlid

These apply to the whole repository. Use the [PRD](PRD-Zenlid.md) for product goals and rules, the [roadmap](docs/ROADMAP.md) for version boundaries, and the [findings](docs/temuan.md) for evidence. Technical specifications explain the implementation. If an important conflict appears, raise it and settle it with the owner before you implement that part.

## Before you change code

- In every Zenlid prompt and session, run terminal commands through RTK to save tokens. Use `rtk <command>` where it is supported, or `rtk proxy <command>` for other commands and for output that must stay complete. The built-in tools for reading, editing and navigating code are still used directly.

- Check the working tree and the instructions that apply in the target folder. Preserve the user's changes.
- The owner opened development of all of v0.1 (A1–A7) while the [Phase 0 validation](docs/FASE-0.md) is running. This does not mean that Phase 0 has passed, and it is no permission to release or to start v0.5.
- When asked to continue development, take the next task that is ready in the [roadmap](docs/ROADMAP.md) without asking for confirmation of each patch. If one task is blocked, continue with an independent part. Collect evidence that waits for the owner in the [checklist](docs/temuan.md#checklist-waiting-for-the-owner). Respect requests that have a narrower scope or have been stopped.
- Read only the relevant parts. Decisions labeled **proposal** must remain open to review. Do not silently change product defaults that have not been approved.
- Use stable Rust, MSVC x64. UI text, identifiers, code comments and all Markdown files are in English.

## Limits on changes

- Write code, icon designs and assets from scratch. Do not carry over code, configuration, shaders, icons or assets from reference projects.
- The allowed direct dependencies are `windows`, `serde`, `serde_json` with `preserve_order`, and one light HTTPS client without an async runtime once a feature needs it. Phase 0 needs no HTTP client. Ask for approval of additions outside the PRD or the scope of the task.
- `zenlid-core` must be testable without Windows. Pass time in as a parameter. Keep FFI at the platform boundary, limit `unsafe`, and explain the invariants of each block with a `SAFETY` comment.
- Keep the UI thread free of blocking I/O. There is no active drawing loop at rest.

## Data and testing

Use an isolated test profile through `CLAUDE_CONFIG_DIR`. Do not change the real Claude configuration. Do not access credentials or store raw payloads. Use synthetic fixtures until redacted data can be reviewed. There are no permission decisions through the notch in Phase 0 or v0.1. Do not run real probes in CI.

Once the workspace is available, run the matching checks at the root of the repository.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release --target x86_64-pc-windows-msvc
```

On a host other than Windows, run the core tests if possible. State specifically which parts have not been tested. Do not report manual results that come from a simulation or from compiling.

## When you hand over a change

Report the task ID, the changed files, the new behavior, the commands with their results, and the remaining risks. Add redacted test evidence to the [findings](docs/temuan.md). Do not write hypothetical results as measurements. Avoid releases, pushes or changes to user settings that were not requested.

## Limits of the 1.6 research

Review [agents](docs/RISET-AGEN.md), [animation](docs/ANIMASI-KARTU.md) and [media](docs/MUSIK-DAN-LIRIK.md) before you judge a change of scope. A request for research gives no permission to install hooks, change configuration, run account CLIs, fetch lyrics or build an implementation. When an implementation is requested later, use a test profile for each host and the passive output contract of each one. Do not enable integrations through a migration.

## Design reference

[DESIGN.md](DESIGN.md) and the [tokens](design/tokens.json) define the appearance. The HTML prototype is for review only. Keep the native renderer. Tell the initial budgets B01–B03 apart from the optimization targets O01–O06 in the [measurement protocol](docs/PERFORMA.md).
