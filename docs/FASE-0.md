# Phase 0 · Proof on Windows 11

[Home](../README.md) · [Test criteria](PENGUJIAN.md) · [Enter results here](temuan.md)

**The goal** is to determine whether Zenlid can read quota and session status safely while keeping the notch light. All commands here are a guide for the Windows test machine. The Phase 0 test implementation is in the workspace; the actual status and evidence are recorded in the [findings](temuan.md).

## P0-01 · Workspace and initial checks

Use Windows 11 x64, Rust stable with the MSVC toolchain, Visual Studio Build Tools with the Desktop development with C++ workload, the Windows SDK and Git. Record the versions with PowerShell.

```powershell
rustup show active-toolchain
rustc -Vv
cargo -V
git --version
Get-Command claude.exe -CommandType Application -ErrorAction SilentlyContinue
```

If a component is missing, follow the [Windows guide for Rust](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup). The Claude CLI is not needed to build the sample UI.

1. Set up a Cargo virtual workspace at the root, the `crates` and `fixtures` folders and the `.github/workflows/ci.yml` workflow. Make `zenlid-core` a library and `zenlid-app` and `zenlid-hook` binaries. The app's binary target is named `zenlid`. Postpone `zenlid-settings` until the v0.1 toolkit selection.
2. Apply the release profile from PRD section 12. Commit `Cargo.lock` for the application workspace after dependency resolution succeeds. Ignore `target/`, logs, caches, local configuration, and raw test material.
3. CI runs on `windows-latest` for pushes and pull requests, with minimum access `contents: read`. Use reviewed checkout and toolchain actions, format, lint, fixture tests and a release build. Do not include a Claude account, trigger real sessions, or assume the runner represents a 165 Hz desktop.
4. Run the [four repo checks](../AGENTS.md) from the root. Check the binary names in `target\x86_64-pc-windows-msvc\release`. Save the status of each check.

**Passed** when the build and tests run locally on Windows and in Windows CI. Core is free of platform imports. If the remote repo does not exist yet, mark CI as pending and continue with independent proof.

## P0-02 · Test the limit source once

### Separate the profile

Open a new PowerShell session for testing. The following block creates two new folders with a random identity. The configuration folder is used only for testing. The probe working folder must be empty. Do not use `Zenlid\probe`, because the app refuses to read limits if that folder contains anything. No variables are changed permanently.

```powershell
$runId = [guid]::NewGuid().ToString('N')
$root = Join-Path $env:LOCALAPPDATA "Zenlid\test\$runId"
$config = Join-Path $root 'claude'
$probe = Join-Path $root 'probe'
New-Item -ItemType Directory -Path $config, $probe -ErrorAction Stop | Out-Null
$env:CLAUDE_CONFIG_DIR = $config
$cli = (Get-Command claude.exe -CommandType Application -ErrorAction Stop |
    Select-Object -First 1).Source
& $cli --version
```

If the CLI is not found, record `cli_missing`. If the test profile is not logged in yet, the user can sign in through the CLI's official flow in that profile. Do not copy account configuration or credentials from the main profile. Make sure the access rights and sign-in method fit the purpose of the test. Do not assume that file isolation guarantees isolation of the whole system login session.

### Probe and evidence

1. Check flag support with `& $cli --help`. Record the CLI version, the general plan type, the local time and the time zone. Open interactive `/usage` in the test profile and record only the percentages and resets. Stop other activity on the account during the observation where possible.
2. Run once from an empty folder. The block below only shows known meter types, percentages, resets and process status. Do not enable PowerShell transcription, redirection of the raw stream to a file or additional verbose logging. Stop it manually with Ctrl+C if it exceeds 30 seconds. The Rust implementation must enforce its own timeout.

```powershell
$previousProbe = $env:ZENLID_PROBE
Push-Location -LiteralPath $probe -ErrorAction Stop
try {
    $env:ZENLID_PROBE = '1'
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $seen = $false
    & $cli -p '/usage' --output-format stream-json --verbose --safe-mode --no-session-persistence 2>$null |
        ForEach-Object {
            try { $item = $_ | ConvertFrom-Json -ErrorAction Stop } catch { return }
            if ($item.type -eq 'assistant' -and $null -ne $item.usage_report) {
                $seen = $true
                $rows = $item.usage_report.rate_limits.limits
                if ($null -eq $rows) { 'meters unavailable' }
                else {
                    foreach ($row in $rows) {
                        if ($row.kind -in @('session','weekly_all','weekly_scoped')) {
                            [PSCustomObject]@{
                                Kind = $row.kind
                                Used = $row.percent
                                Reset = $row.resets_at
                            }
                        }
                    }
                }
            }
        }
    $exitCode = $LASTEXITCODE
    $watch.Stop()
    [PSCustomObject]@{ Report = $seen; ExitCode = $exitCode; Ms = $watch.ElapsedMilliseconds }
} finally {
    $env:ZENLID_PROBE = $previousProbe
    Pop-Location
    Remove-Variable item, rows, row -ErrorAction SilentlyContinue
}
```

3. Compare the numbers for the same window and time zone before checking rounding. If there is only text, do not record its content. Classify the result according to the following table.
4. Record the CLI's process duration and peak memory separately from Zenlid. Check for any indication of a model response, token usage or cost. If there is any, or the result is ambiguous, stop repeating and report it.
5. Only if the first probe succeeds and the owner approves repeated tests, make observations up to **20 times in total**. Record the actual number of attempts, limit changes, and the median and worst duration. If the meter is rounded, write “no change visible at the meter's resolution”. Avoid concluding that the cost is zero.

| Result | Next step |
| --- | --- |
| `session` and `weekly_all` valid | Compare with the interactive CLI and Desktop for the same account |
| Only one window | Show partial data. Check whether the comparison source really provides the other window |
| `usage_report` missing | Check the version, login mode, plan and flag support. Do not switch the login automatically |
| `rate_limits` or `limits` null | Data is unavailable. Do not fill in zero |
| `limits` empty | No meters were reported. Distinguish this from broken JSON |
| CLI missing, offline or timeout | Simulate the degraded UI. There is no retry loop in Phase 0 |

**Check without an account.** `rtk proxy powershell -NoProfile -ExecutionPolicy Bypass -File tools\Test-UsageReport.ps1 -SelfTest` uses only synthetic data, without starting Claude. `meters_reported` means both main meters are valid; `meters_partial` means there is a valid reading but one or both main meters are unavailable. `no_known_meters` marks new types only, `invalid_meters` marks a list without valid readings that contains broken entries. `invalid_report` distinguishes a broken format from `report_missing`, `meters_unavailable` and `no_meters`. Also check `invalidLines`, `invalidMeters` and `unknownMeters` if part of the data was read successfully.

**Fallback path.** Only in the test profile and with approval, observe `rate_limits` from the status line after the first API response in a session that is genuinely in use. Test a missing window. If only this path succeeds, report the limitation for Desktop-only users and ask for a decision before changing the primary source.

## P0-03 · Passive hook and two hosts

Build a minimal helper and local receiver according to the [data contract](KONTRAK-DATA.md). Start with synthetic fixtures. Test a missing pipe, a busy pipe, a broken payload, duplicate helpers, probe events and closing the app. Make sure stdout and stderr are empty, the exit code is 0 and latency is recorded.

A minimal complete configuration example, **only for a new test profile** after the executable is available. Replace the example location with the absolute path of the build output. Do not overwrite a configuration file that contains other settings.

```json
{
  "hooks": {
    "PermissionRequest": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "C:/zenlid/target/x86_64-pc-windows-msvc/release/zenlid-hook.exe",
            "args": ["event"],
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

1. Start a new interactive session in an empty demo directory. Verify that the host recognizes the hook. Add groups with the same pattern for `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` and `SessionEnd` where supported. Test other events from the PRD with fixtures first.
2. Use a simple demo task that touches a test file, for example creating `demo.txt` in the demo directory. Keep the normal permission policy. If the host does not ask for permission, record that condition. Do not force it through global policy changes.
3. Test local Desktop separately. Follow the [Desktop instructions](https://code.claude.com/docs/en/desktop) on `CLAUDE_CONFIG_DIR`, quit completely and reopen. Do not rely on variables from another terminal. If you cannot prove that the test profile is active, use an isolated Windows test profile or mark it as blocked.
4. Run two sessions at the same time, answer through the original host and match the status order per session. There must be no Allow or Deny button in Zenlid. Distinguish an origin set by the tester from an origin detected automatically.
5. Record only event categories, relative times, substitute IDs and results. Check the JSONL format in the demo project, including duplicate lines and subagents if any. Recreate fixtures from the allowed fields. Do not copy the source files.
6. After the test, close the sessions, remove only the test entries, restore the Desktop environment settings that were changed for testing, then close the test PowerShell. Keep the test profile until active processes stop. Do not delete the user's Claude folder.

## P0-04 and P0-05 · Shape and motion

Build the notch from the [UX specification](UX.md) with three visible states and synthetic data. Use local test input to trigger notice and done events. Test hover, click, target changes while moving, clicks on transparent corners, 100/125/150% scale, Windows animations off and two monitors with different refresh rates. Separate the 30 fps ring drawing from the adaptive shape and card transitions, 75 fps maximum. Record focus and frame time following the [test plan](PENGUJIAN.md).

For manual click-through, run `powershell -NoProfile -ExecutionPolicy Bypass -File tools\Test-NotchClickThrough.ps1` after a release build is available. The harness waits until the notch is visible. The classifier can hide it when a window without a caption covers the primary monitor; that condition does not prove full screen. Press Ctrl+C to cancel. Click the `LC`, `BL`, `BC`, `BR`, and `RC` markers with a physical mouse; the counter changes only when the window below the notch receives the click. Press `Finish` to close the probe and preview. The harness result does not test monitor swaps or other DPIs; record the version, scale and actual results in the [findings](temuan.md).

## P0-06 · Measure and make a decision

Use a release build without a debugger. Measure closed idle for one hour with static data and repeat with the passive hook receiver. Separate child processes. Fill in the evidence and decision tables in the [findings](temuan.md). If one requirement is not yet proven, report that requirement as pending. Continue independent proof and A1–A7 development according to [K21](KEPUTUSAN.md). Synthetic results do not replace real evidence.

## Additional 1.5 experiments after development is permitted

P0-02 and P0-03 above are specific to Claude. Follow the [agent validation order](RISET-AGEN.md) along with X01–X12 in [testing](PENGUJIAN.md). Start with synthetic data. Test one host at a time before testing simultaneous sessions. No cross-host configuration may be assumed to be compatible. Do not run account probes to complete document research tasks.

## P0-06 refinement for 1.6

Run B01 and O01 with separate process scopes according to [PERFORMA.md](PERFORMA.md). Review the [synthetic scenarios](../fixtures/scenarios.json) to measure the impact of rotation. Mark O02–O06 as pending if the modules are not available yet.
