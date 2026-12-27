# Zenlid

Zenlid is a native Windows 11 notch in development. The design places media on the left and coding-agent sessions on the right so you can check what needs attention without switching windows. Permission requests are handled in the app that raised them.

**Current status:** Phase 0, P0-01. You can try the offline prototype or build and test the Rust workspace. Both executables currently start and exit immediately. The native notch, integrations, and installer are planned.

## Try the prototype

1. Clone the repository or download and extract its ZIP from GitHub.
2. Open [the HTML prototype](design/Zenlid-Prototype-v1.6.html) in Edge or Chrome.
3. Select **Agen berikutnya** to advance to the next agent. Use **Simulasi izin** to preview a permission request and **Selesai di Claude** to dismiss it.

The prototype uses synthetic data and runs offline without accounts. Its controls are in Indonesian. You can also browse [all 12 designs](design/Zenlid-UI-v1.6.svg).

## Build on Windows

You need Windows 11 x64, Git, Rust stable through rustup, and Visual Studio or Visual Studio Build Tools with the **Desktop development with C++** workload and a Windows SDK. See [Microsoft's Rust setup guide](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup).

Run these commands in PowerShell:

```powershell
git clone https://github.com/meryzennn/zenlid.git
cd zenlid
rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --component rustfmt,clippy
cargo +stable-x86_64-pc-windows-msvc build --locked --workspace --release --target x86_64-pc-windows-msvc
```

Cargo writes `zenlid.exe` and `zenlid-hook.exe` to `target\x86_64-pc-windows-msvc\release\`. The workspace uses Rust's standard library at this stage.

## Run the checks

```powershell
cargo +stable-x86_64-pc-windows-msvc fmt --all -- --check
cargo +stable-x86_64-pc-windows-msvc clippy --locked --workspace --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-msvc test --locked --workspace
```

The smoke tests launch both executables and verify that they exit successfully with no output. See the [validation log](docs/temuan.md) for results.

## Project layout

| Path | Purpose |
| --- | --- |
| `crates/zenlid-core` | Platform-independent Rust library for application logic |
| `crates/zenlid-app` | Entry point for the future Win32 desktop app |
| `crates/zenlid-hook` | Entry point for the future short-lived event helper |
| `design/` and `fixtures/` | Offline prototype, editable designs, and synthetic scenarios |
| `docs/` | Architecture, roadmap, privacy requirements, test plans, and results |

The planned renderer uses Direct2D, DirectWrite, and DirectComposition. The app is designed to redraw on changes and stop presenting frames when idle. The idle targets of 15 MB or less and under 0.1% CPU, along with smooth animation at 165 Hz, still require measurement.

See the [product specification](PRD-Zenlid.md), [architecture](docs/ARSITEKTUR.md), [roadmap](docs/ROADMAP.md), [Phase 0 plan](docs/FASE-0.md), and [contributor instructions](AGENTS.md). Most project documents are in Indonesian.

## License

The project owner has yet to choose a license.
