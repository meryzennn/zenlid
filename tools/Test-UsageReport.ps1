[CmdletBinding(DefaultParameterSetName = 'Probe')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Probe')]
    [guid] $RunId,

    [Parameter(Mandatory, ParameterSetName = 'Probe')]
    [switch] $BaselineChecked,

    [Parameter(Mandatory, ParameterSetName = 'SelfTest')]
    [switch] $SelfTest
)

$ErrorActionPreference = 'Stop'

function Get-UsageSummary([string] $Stream) {
    $report = $null
    $activity = $false
    $invalid = 0
    foreach ($line in ($Stream -split '\r?\n')) {
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        try {
            $event = ConvertFrom-Json -InputObject $line
        } catch {
            $invalid++
            continue
        }
        if ($event.type -eq 'assistant' -and $null -ne $event.usage_report) {
            $report = $event.usage_report
            $activity = $activity -or $report.session.total_api_duration_ms -gt 0 -or
                $report.session.total_cost_usd -gt 0
        } elseif ($event.type -eq 'assistant') {
            $activity = $true
        }
        if ($event.type -eq 'result') {
            $activity = $activity -or $event.duration_api_ms -gt 0 -or $event.total_cost_usd -gt 0 -or
                $event.usage.input_tokens -gt 0 -or $event.usage.output_tokens -gt 0 -or
                $event.usage.cache_creation_input_tokens -gt 0 -or $event.usage.cache_read_input_tokens -gt 0
        }
    }
    $rows = $report.rate_limits.limits
    $meters = @(foreach ($row in $rows) {
        if ($row.kind -notin 'session', 'weekly_all', 'weekly_scoped') { continue }
        $percent = $row.percent
        if (($percent -isnot [int] -and $percent -isnot [long] -and $percent -isnot [double] -and
            $percent -isnot [decimal]) -or
            $percent -lt 0 -or $percent -gt 100) { continue }
        $reset = [DateTimeOffset]::MinValue
        $resetUtc = if ($row.resets_at -is [string] -and
            $row.resets_at -match '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,7})?(Z|[+-]\d{2}:\d{2})$' -and
            [DateTimeOffset]::TryParse($row.resets_at, [ref] $reset)) {
            $reset.ToUniversalTime().ToString('o')
        }
        [pscustomobject]@{ kind = $row.kind; usedPercent = $percent; resetUtc = $resetUtc }
    })
    $meterStatus = if ($null -eq $report) { 'report_missing' }
        elseif ($null -eq $rows) { 'meters_unavailable' }
        elseif ($rows.Count -eq 0) { 'no_meters' }
        else { 'meters_reported' }
    [pscustomobject]@{
        meterStatus = $meterStatus
        meters = $meters
        invalidLines = $invalid
        modelActivityDetected = $activity
    }
}

if ($SelfTest) {
    $missing = Get-UsageSummary "bad JSON`n{""type"":""result"",""usage"":{""output_tokens"":1}}"
    if ($missing.meterStatus -ne 'report_missing' -or $missing.invalidLines -ne 1 -or
        !$missing.modelActivityDetected) { throw 'Missing-report self-test failed.' }
    $empty = Get-UsageSummary '{"type":"assistant","usage_report":{"rate_limits":{"limits":[]}}}'
    if ($empty.meterStatus -ne 'no_meters' -or $empty.modelActivityDetected) {
        throw 'Empty-meter self-test failed.'
    }
    $valid = Get-UsageSummary '{"type":"assistant","usage_report":{"rate_limits":{"limits":[{"kind":"session","percent":0,"resets_at":"2026-12-27T12:00:00Z"},{"kind":"weekly_all","percent":38.5},{"kind":"weekly_scoped","percent":105},{"kind":"future_kind","percent":1}]}}}'
    if ($valid.meterStatus -ne 'meters_reported' -or ($valid.meters.kind -join ',') -ne 'session,weekly_all' -or
        $valid.meters[0].usedPercent -ne 0 -or !$valid.meters[0].resetUtc -or $valid.meters[1].usedPercent -ne 38.5) {
        throw 'Known-meter self-test failed.'
    }
    'Three synthetic probe summary checks passed.'
    return
}

if (!$BaselineChecked) { throw 'Check /usage interactively in the isolated test profile first.' }
$id = $RunId.ToString('N')
$config = Join-Path $env:LOCALAPPDATA "Zenlid\test\$id\claude"
$folder = Join-Path $env:LOCALAPPDATA "Zenlid\probe\$id"
foreach ($path in $config, $folder) {
    $dir = Get-Item -LiteralPath $path
    if (!$dir.PSIsContainer -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'The test paths must be ordinary directories.'
    }
}
if (Get-ChildItem -LiteralPath $folder -Force | Select-Object -First 1) { throw 'The probe directory must be empty.' }

$shim = (Get-Command claude.cmd -CommandType Application).Source
$cli = Join-Path (Split-Path -Parent $shim) 'node_modules\@anthropic-ai\claude-code\bin\claude.exe'
$start = [Diagnostics.ProcessStartInfo]::new($cli)
$start.WorkingDirectory = $folder
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.RedirectStandardInput = $true
$start.EnvironmentVariables['CLAUDE_CONFIG_DIR'] = $config
$start.EnvironmentVariables['ZENLID_PROBE'] = '1'
foreach ($key in @('ANTHROPIC_API_KEY', 'ANTHROPIC_AUTH_TOKEN', 'CLAUDE_CODE_OAUTH_TOKEN',
    'ANTHROPIC_BASE_URL', 'CLAUDE_CODE_USE_BEDROCK', 'CLAUDE_CODE_USE_VERTEX', 'CLAUDE_CODE_USE_FOUNDRY')) {
    $start.EnvironmentVariables.Remove($key)
}

$start.Arguments = 'auth status'
$process = [Diagnostics.Process]::Start($start)
try {
    $process.StandardInput.Close()
    $statusOutput = $process.StandardOutput.ReadToEndAsync()
    $statusError = $process.StandardError.ReadToEndAsync()
    if (!$process.WaitForExit(5000)) {
        $process.Kill()
        throw 'Isolated login check timed out.'
    }
    if (![Threading.Tasks.Task]::WaitAll(@($statusOutput, $statusError), 1000)) {
        throw 'Isolated login check did not close its output streams.'
    }
    try { $status = ConvertFrom-Json -InputObject $statusOutput.GetAwaiter().GetResult() }
    catch { throw 'Unable to verify the isolated login.' }
    if ($process.ExitCode -ne 0 -or !$status.loggedIn -or $status.authMethod -ne 'claude.ai' -or
        $status.configDirectory -ne $config) { throw 'Sign in to Claude in the isolated test profile first.' }
} finally {
    $process.Dispose()
}

$start.Arguments = '-p "/usage" --output-format stream-json --verbose --safe-mode --no-session-persistence'
$timer = [Diagnostics.Stopwatch]::StartNew()
$process = [Diagnostics.Process]::Start($start)
try {
    $process.StandardInput.Close()
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    $peak = $null
    while (!$process.HasExited -and $timer.ElapsedMilliseconds -lt 30000) {
        $process.Refresh()
        try { $peak = [Math]::Max([long] $peak, $process.PeakWorkingSet64) }
        catch [InvalidOperationException] {
            if (!$process.HasExited) { throw }
        }
        [void] $process.WaitForExit(50)
    }
    $timedOut = !$process.HasExited
    if ($timedOut) { $process.Kill() }
    $timer.Stop()
    if ($timedOut -or ![Threading.Tasks.Task]::WaitAll(@($stdout, $stderr), 1000)) {
        [pscustomobject]@{ timedOut = $timedOut; outputComplete = $false; elapsedMs = $timer.ElapsedMilliseconds }
        return
    }
    $summary = Get-UsageSummary $stdout.GetAwaiter().GetResult()
    [pscustomobject]@{
        exitCode = $process.ExitCode
        elapsedMs = $timer.ElapsedMilliseconds
        peakWorkingSetObservedBytes = $peak
        meterStatus = $summary.meterStatus
        meters = $summary.meters
        invalidLines = $summary.invalidLines
        modelActivityDetected = $summary.modelActivityDetected
    }
} finally {
    $process.Dispose()
}
