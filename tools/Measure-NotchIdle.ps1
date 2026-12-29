[CmdletBinding(DefaultParameterSetName = 'Preview')]
param(
    [ValidateRange(5, 3600)]
    [int] $Seconds = 3600,

    [Parameter(ParameterSetName = 'Preview')]
    [switch] $RequireDemoListener,

    [Parameter(Mandatory)]
    [string] $OutputDirectory,

    [Parameter(Mandatory, ParameterSetName = 'Benchmark')]
    [ValidateSet('B01', 'B02', 'B03')]
    [string] $Scenario,

    [Parameter(ParameterSetName = 'Benchmark')]
    [ValidateRange(1, 3)]
    [int] $Runs = 1,

    # Supplied by the builder: the checkout's HEAD need not match the release binary.
    [ValidatePattern('\A[0-9a-fA-F]{7,40}\z')]
    [string] $BuildCommit
)

$ErrorActionPreference = 'Stop'

if (!('NotchWindowProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

public static class NotchWindowProbe {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string className, string title);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")]
    public static extern int GetWindowRgnBox(IntPtr window, out Rect rect);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr GetProp(IntPtr window, string name);
    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    public static extern IntPtr GetDC(IntPtr window);
    [DllImport("user32.dll")]
    public static extern int ReleaseDC(IntPtr window, IntPtr dc);
    [DllImport("gdi32.dll")]
    public static extern int GetDeviceCaps(IntPtr dc, int index);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern bool WaitNamedPipe(string name, uint milliseconds);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern SafeFileHandle CreateFile(string name, uint access, uint share,
        IntPtr security, uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll")]
    public static extern bool GetNamedPipeServerProcessId(SafeFileHandle pipe, out uint pid);
}
'@
}

function Get-RunEnvironment {
    # Do not serialize CIM objects, host names, custom plan names or process lists.
    $windows = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -Name CurrentBuildNumber, UBR
    $system = Get-CimInstance Win32_ComputerSystem -Property TotalPhysicalMemory, NumberOfLogicalProcessors
    $plan = Get-CimInstance -Namespace root\cimv2\power -ClassName Win32_PowerPlan -Filter 'IsActive = True' `
        -Property InstanceID -ErrorAction SilentlyContinue
    $scheme = if ($plan.InstanceID -match '\{([a-f0-9-]{36})\}') { $Matches[1] }
    $dc = [NotchWindowProbe]::GetDC([IntPtr]::Zero)
    if ($dc -eq [IntPtr]::Zero) { throw 'Could not inspect the primary display.' }
    try {
        [pscustomobject]@{
            windowsBuild = "$($windows.CurrentBuildNumber).$($windows.UBR)"
            cpu = @((Get-CimInstance Win32_Processor -Property Name).Name)
            logicalCpus = $system.NumberOfLogicalProcessors
            physicalMemoryBytes = $system.TotalPhysicalMemory
            graphics = @(Get-CimInstance Win32_VideoController -Property Name, DriverVersion |
                Select-Object Name, DriverVersion)
            primaryWidthPx = [NotchWindowProbe]::GetDeviceCaps($dc, 8)
            primaryHeightPx = [NotchWindowProbe]::GetDeviceCaps($dc, 10)
            primaryRefreshHz = [NotchWindowProbe]::GetDeviceCaps($dc, 116)
            powerScheme = $scheme
            processCount = (Get-CimInstance Win32_OperatingSystem -Property NumberOfProcesses).NumberOfProcesses
        }
    } finally {
        [void] [NotchWindowProbe]::ReleaseDC([IntPtr]::Zero, $dc)
    }
}

function Get-RunSummary {
    param($Samples, $Failure, $Interruption, $ListenerVerified, $Dpi, $Machine, $Run)

    $end = $Samples[-1]
    $cutoff = $end.Time - [Math]::Min(300, $Seconds)
    $start = $Samples | Where-Object { $_.Time -ge $cutoff - 0.5 } | Select-Object -First 1
    $lastBytes = @($Samples | Where-Object { $_.Time -ge $start.Time } | ForEach-Object Bytes | Sort-Object)
    $middle = [int][Math]::Floor($lastBytes.Count / 2)
    $median = if ($lastBytes.Count % 2) { $lastBytes[$middle] } else {
        ($lastBytes[$middle - 1] + $lastBytes[$middle]) / 2
    }
    $maxGap = 0.0
    for ($i = 1; $i -lt $Samples.Count; $i++) {
        $maxGap = [Math]::Max($maxGap, $Samples[$i].Time - $Samples[$i - 1].Time)
    }
    $notCompact = @($Samples | Where-Object { !$_.Compact }).Count
    $cpuDelta = $end.Cpu - $start.Cpu
    $wallDelta = $end.Time - $start.Time
    $duration = $end.Time - $Samples[0].Time
    $cpuPercent = if ($wallDelta -gt 0) { 100 * $cpuDelta / ($Machine.logicalCpus * $wallDelta) }
    $valid = !$Failure -and !$Interruption -and $Samples.Count -eq ($Seconds + 1) -and
        $maxGap -le 2.5 -and $duration -ge $Seconds -and $cpuDelta -ge 0
    $result = if (!$valid) { 'invalid' }
        elseif (!$Scenario -or $Seconds -lt 3600) { 'diagnostic' }
        elseif ([Math]::Abs($wallDelta - 300) -gt 0.5) { 'invalid' }
        elseif ($end.Bytes -lt $benchmark.Bytes -and $cpuPercent -lt $benchmark.Cpu) { 'pass' }
        else { 'fail' }

    [pscustomobject]@{
        requestedSeconds = $Seconds
        wallSeconds = $duration
        samples = $Samples.Count
        maxSampleGapSeconds = $maxGap
        samplesNotCompact = $notCompact
        validIdleSeries = $valid -and $notCompact -eq 0 -and
            (!$Scenario -or ($Scenario -eq 'B01' -and $result -in 'pass', 'fail'))
        failure = $Failure
        interruptionReason = $Interruption
        listenerVerified = $ListenerVerified
        executableSha256 = $hash
        logicalCpus = $Machine.logicalCpus
        dpi = $Dpi
        privateWorkingSetAtEndBytes = $end.Bytes
        medianBytesLastWindow = $median
        p95BytesLastWindow = $lastBytes[[int][Math]::Ceiling(0.95 * $lastBytes.Count) - 1]
        peakBytesLastWindow = $lastBytes[-1]
        peakBytesRun = ($Samples | Measure-Object Bytes -Maximum).Maximum
        cpuSecondsLastWindow = $cpuDelta
        cpuWindowSeconds = $wallDelta
        cpuPercentOfMachineLastWindow = $cpuPercent
        scenario = $Scenario
        scope = 'main'
        run = $Run
        runResult = $result
        workload = $mode
        dataSource = 'synthetic'
        build = 'release x86_64-pc-windows-msvc'
        buildCommit = $BuildCommit
        executableBytes = $exe.Length
        environment = $Machine
    }
}

function Invoke-NotchRun {
    param($Directory, $Run)

    if ([NotchWindowProbe]::FindWindow($windowClass, $windowTitle) -ne [IntPtr]::Zero) {
        throw 'Exit the existing Zenlid preview before starting an independent run.'
    }
    $machine = if ($Scenario) { Get-RunEnvironment } else {
        [pscustomobject]@{ logicalCpus = [Environment]::ProcessorCount }
    }
    $id = $memory = $file = $process = $fixture = $null
    $samples = [Collections.Generic.List[object]]::new()
    $failure = $interruption = $null

    try {
        if ($Scenario) {
            $fixture = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName()))
            $launch = [Diagnostics.ProcessStartInfo]::new($exe.FullName, $mode)
            $launch.UseShellExecute = $false
            foreach ($key in 'APPDATA', 'LOCALAPPDATA', 'CLAUDE_CONFIG_DIR') {
                $launch.EnvironmentVariables[$key] = $fixture.FullName
            }
            $process = [Diagnostics.Process]::Start($launch)
        } else {
            $process = Start-Process -FilePath $exe.FullName -ArgumentList $mode -PassThru
        }
        if (!$process.WaitForInputIdle(6000) -or $process.HasExited) { throw 'Preview did not start.' }
        if ((Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash -ne $hash) {
            throw 'The release executable changed between runs.'
        }
        $window = [NotchWindowProbe]::FindWindow($windowClass, $windowTitle)
        [uint32] $windowPid = 0
        [void] [NotchWindowProbe]::GetWindowThreadProcessId($window, [ref] $windowPid)
        if ($process.Id -ne $windowPid) { throw 'Preview window does not belong to the measured process.' }
        $dpi = [NotchWindowProbe]::GetDpiForWindow($window)
        if ($dpi -eq 0) { throw 'Could not read preview DPI.' }
        $listenerVerified = $false
        if ($RequireDemoListener) {
            $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
            $name = "\\.\pipe\zenlid-$sid-$($process.SessionId)-demo"
            $timeout = [Diagnostics.Stopwatch]::StartNew()
            do {
                if ([NotchWindowProbe]::WaitNamedPipe($name, 50)) {
                    # FILE_WRITE_DATA, OPEN_EXISTING, and identification-only security QoS.
                    $pipe = [NotchWindowProbe]::CreateFile($name, 2, 0, [IntPtr]::Zero, 3, 0x00110000, [IntPtr]::Zero)
                    try {
                        [uint32] $serverPid = 0
                        $listenerVerified = !$pipe.IsInvalid -and
                            [NotchWindowProbe]::GetNamedPipeServerProcessId($pipe, [ref] $serverPid) -and
                            $serverPid -eq $process.Id
                    } finally {
                        $pipe.Dispose()
                    }
                }
                if (!$listenerVerified) { Start-Sleep -Milliseconds 25 }
            } until ($listenerVerified -or $timeout.ElapsedMilliseconds -ge 3000)
            if (!$listenerVerified) { throw 'The demo listener was not owned by the preview process.' }
        }
        $renderDpi = if ($Scenario) { [Math]::Floor(([Math]::Max([int]$dpi, 96) * 4 + 2) / 5) } else { $dpi }
        $compactDip = if ($Scenario -eq 'B01') { 220 } else { 440 }
        $compactWidth = [Math]::Floor($compactDip * $renderDpi / 96 + 0.5)
        $compactHeight = [Math]::Floor(32 * $renderDpi / 96 + 0.5)
        $width = if ($Scenario -eq 'B03') { [Math]::Floor(540 * $renderDpi / 96 + 0.5) } else { $compactWidth }
        $height = if ($Scenario -eq 'B03') { [Math]::Floor(390 * $renderDpi / 96 + 0.5) } else { $compactHeight }
        $instance = (Get-Counter '\Process(zenlid*)\ID Process').CounterSamples |
            Where-Object { $_.CookedValue -eq $process.Id } | Select-Object -First 1 -ExpandProperty InstanceName
        if (!$instance) { throw 'The preview performance counter was not found.' }

        $id = [Diagnostics.PerformanceCounter]::new('Process', 'ID Process', $instance, $true)
        $memory = [Diagnostics.PerformanceCounter]::new('Process', 'Working Set - Private', $instance, $true)
        $file = [IO.StreamWriter]::new((Join-Path $Directory.FullName 'samples.csv'))
        $file.AutoFlush = $true
        $culture = [Globalization.CultureInfo]::InvariantCulture
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $firstSampleTime = 0.0
        $file.WriteLine('elapsed_seconds,private_ws_bytes,cpu_seconds,window_visible,window_width_px,window_height_px,compact_visible')
        for ($second = 0; $second -le $Seconds; $second++) {
            $remaining = ($firstSampleTime + $second) * 1000 - $clock.Elapsed.TotalMilliseconds
            if ($remaining -gt 0) { Start-Sleep -Milliseconds ([int][Math]::Ceiling($remaining)) }
            $process.Refresh()
            if ($process.HasExited) { throw 'The preview exited before measurement finished.' }
            [void] [NotchWindowProbe]::GetWindowThreadProcessId($window, [ref] $windowPid)
            if ($id.RawValue -ne $process.Id -or $windowPid -ne $process.Id) {
                throw 'The preview lost its process identity.'
            }
            $bytes = $memory.RawValue
            if ($bytes -le 0) { throw 'The private working set sample was invalid.' }
            $rect = New-Object NotchWindowProbe+Rect
            # The window has a fixed size. Its region is the visible notch shape.
            $hasRect = [NotchWindowProbe]::GetWindowRgnBox($window, [ref] $rect) -ne 0
            $visible = [NotchWindowProbe]::IsWindowVisible($window)
            $hidden = [NotchWindowProbe]::GetProp($window, 'Zenlid.Idle.Hidden').ToInt64()
            $actualWidth = if ($hasRect) { $rect.Right - $rect.Left } else { 0 }
            $actualHeight = if ($hasRect) { $rect.Bottom - $rect.Top } else { 0 }
            $interruption = if (!$visible -or $hidden) {
                switch ($hidden) {
                    1 { 'primary_fullscreen' }
                    2 { 'display_off' }
                    3 { 'primary_fullscreen_and_display_off' }
                    4 { 'system_suspend' }
                    default { 'hidden_unknown' }
                }
            } elseif ([NotchWindowProbe]::GetDpiForWindow($window) -ne $dpi) {
                'dpi_changed'
            } elseif ($actualWidth -ne $width -or $actualHeight -ne $height) {
                'unexpected_shape'
            } elseif ($Scenario -and [NotchWindowProbe]::GetProp($window, 'Zenlid.Benchmark').ToInt64() -ne $benchmark.Id) {
                # B02 is asserted by the app only while the working ring is active.
                'workload_mismatch'
            }
            $row = [pscustomobject]@{
                Time = $clock.Elapsed.TotalSeconds
                Bytes = $bytes
                Cpu = $process.TotalProcessorTime.TotalSeconds
                Visible = $visible
                Width = $actualWidth
                Height = $actualHeight
                Compact = $visible -and $actualWidth -eq $compactWidth -and $actualHeight -eq $compactHeight
            }
            if ($second -eq 0) { $firstSampleTime = $row.Time }
            $samples.Add($row)
            $file.WriteLine([string]::Format($culture, '{0:F6},{1},{2:F6},{3},{4},{5},{6}', @(
                $row.Time, $row.Bytes, $row.Cpu, [int] $row.Visible, $row.Width, $row.Height,
                [int] $row.Compact
            )))
            if ($interruption) {
                throw "The notch left its expected state (reason=$interruption, visible=$visible, width=$actualWidth, height=$actualHeight)."
            }
        }
    } catch {
        if ($samples.Count -eq 0) { throw }
        $failure = $_
    } finally {
        try {
            if ($process -and !$process.HasExited) {
                $null = $process.CloseMainWindow()
                if (!$process.WaitForExit(3000)) {
                    $process.Kill()
                    $process.WaitForExit()
                }
            }
        } finally {
            foreach ($resource in @($process, $file, $memory, $id)) {
                if ($null -ne $resource) { $resource.Dispose() }
            }
            if ($fixture) { Remove-Item -LiteralPath $fixture.FullName -Recurse -Force }
        }
    }
    # Exception messages can include local paths. Keep them out of the report.
    $reason = if ($interruption) { $interruption } elseif ($failure) { 'measurement_failed' }
    $summary = Get-RunSummary $samples $reason $interruption $listenerVerified $dpi $machine $Run
    $summary | ConvertTo-Json -Depth 5 | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $Directory.FullName 'summary.json')
    $summary
    if ($failure) { throw $failure }
}

$windowClass = 'Zenlid.Preview'
$windowTitle = 'Zenlid Preview'
$mode = '--idle-preview'
if ($Scenario) {
    $Scenario = $Scenario.ToUpperInvariant()
    $mode = "--benchmark-$($Scenario.ToLowerInvariant())"
    $benchmark = @{
        B01 = @{ Id = 1; Bytes = 30000000; Cpu = 0.5 }
        B02 = @{ Id = 2; Bytes = 35000000; Cpu = 1.0 }
        B03 = @{ Id = 3; Bytes = 60000000; Cpu = 3.0 }
    }[$Scenario]
}
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Use a new directory for each measurement.' }
$exe = Get-Item -LiteralPath (Join-Path $PSScriptRoot '../target/x86_64-pc-windows-msvc/release/zenlid.exe')
$hash = (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
$root = New-Item -ItemType Directory -Path $OutputDirectory
$previousDpi = [NotchWindowProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($previousDpi -eq [IntPtr]::Zero) { throw 'Could not use physical window coordinates.' }
try {
    for ($run = 1; $run -le $Runs; $run++) {
        $directory = if ($Runs -eq 1) { $root } else {
            New-Item -ItemType Directory -Path $root.FullName -Name ('{0}-{1:D2}' -f $Scenario, $run)
        }
        Invoke-NotchRun $directory $run
    }
} finally {
    [void] [NotchWindowProbe]::SetThreadDpiAwarenessContext($previousDpi)
}
