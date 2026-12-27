[CmdletBinding()]
param(
    [ValidateRange(5, 3600)]
    [int] $Seconds = 3600,

    [switch] $RequireDemoListener,

    [Parameter(Mandatory)]
    [string] $OutputDirectory
)

$ErrorActionPreference = 'Stop'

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
    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern bool WaitNamedPipe(string name, uint milliseconds);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern SafeFileHandle CreateFile(string name, uint access, uint share,
        IntPtr security, uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll")]
    public static extern bool GetNamedPipeServerProcessId(SafeFileHandle pipe, out uint pid);
}
'@

if ([NotchWindowProbe]::SetThreadDpiAwarenessContext([IntPtr](-4)) -eq [IntPtr]::Zero) {
    throw 'Could not use physical window coordinates.'
}
if ([NotchWindowProbe]::FindWindow('Zenlid.Preview', $null) -ne [IntPtr]::Zero) {
    throw 'Exit the existing Zenlid preview before starting an independent run.'
}
if (Test-Path -LiteralPath $OutputDirectory) {
    throw 'Use a new directory for each measurement.'
}

$exe = Get-Item -LiteralPath (Join-Path $PSScriptRoot '../target/x86_64-pc-windows-msvc/release/zenlid.exe')
$hash = (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
$directory = New-Item -ItemType Directory -Path $OutputDirectory
$process = Start-Process -FilePath $exe.FullName -ArgumentList '--idle-preview' -PassThru
if (!$process.WaitForInputIdle(6000) -or $process.HasExited) { throw 'Preview did not start.' }
$window = [NotchWindowProbe]::FindWindow('Zenlid.Preview', 'Zenlid Preview')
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
$width = [Math]::Floor(440 * $dpi / 96 + 0.5)
$height = [Math]::Floor(32 * $dpi / 96 + 0.5)
$instance = (Get-Counter '\Process(zenlid*)\ID Process').CounterSamples |
    Where-Object { $_.CookedValue -eq $process.Id } | Select-Object -First 1 -ExpandProperty InstanceName
if (!$instance) { throw 'The preview performance counter was not found.' }

$id = [Diagnostics.PerformanceCounter]::new('Process', 'ID Process', $instance, $true)
$memory = [Diagnostics.PerformanceCounter]::new('Process', 'Working Set - Private', $instance, $true)
$file = [IO.StreamWriter]::new((Join-Path $directory.FullName 'samples.csv'))
$file.AutoFlush = $true
$culture = [Globalization.CultureInfo]::InvariantCulture
$samples = [Collections.Generic.List[object]]::new()
$clock = [Diagnostics.Stopwatch]::StartNew()
$firstSampleTime = 0.0
$failure = $null
try {
    $file.WriteLine('elapsed_seconds,private_ws_bytes,cpu_seconds,window_visible,window_width_px,window_height_px,compact_visible')
    for ($second = 0; $second -le $Seconds; $second++) {
        $remaining = ($firstSampleTime + $second) * 1000 - $clock.Elapsed.TotalMilliseconds
        if ($remaining -gt 0) { Start-Sleep -Milliseconds ([int][Math]::Ceiling($remaining)) }
        $process.Refresh()
        if ($process.HasExited) { throw 'The preview exited before measurement finished.' }
        if ($id.RawValue -ne $process.Id) { throw 'The preview counter lost its process identity.' }
        $bytes = $memory.RawValue
        if ($bytes -le 0) { throw 'The private working set sample was invalid.' }
        $rect = New-Object NotchWindowProbe+Rect
        # The window has a fixed size. Its region is the visible notch shape.
        $hasRect = [NotchWindowProbe]::GetWindowRgnBox($window, [ref] $rect) -ne 0
        $visible = [NotchWindowProbe]::IsWindowVisible($window)
        $actualWidth = if ($hasRect) { $rect.Right - $rect.Left } else { 0 }
        $actualHeight = if ($hasRect) { $rect.Bottom - $rect.Top } else { 0 }
        $compact = $hasRect -and $visible -and
            ($actualWidth -eq $width) -and ($actualHeight -eq $height)
        $row = [pscustomobject]@{
            Time = $clock.Elapsed.TotalSeconds
            Bytes = $bytes
            Cpu = $process.TotalProcessorTime.TotalSeconds
            Visible = $visible
            Width = $actualWidth
            Height = $actualHeight
            Compact = $compact
        }
        if ($second -eq 0) { $firstSampleTime = $row.Time }
        $samples.Add($row)
        $file.WriteLine([string]::Format($culture, '{0:F6},{1},{2:F6},{3},{4},{5},{6}', @(
            $row.Time, $row.Bytes, $row.Cpu, [int] $row.Visible, $row.Width, $row.Height,
            [int] $row.Compact
        )))
        if (!$compact) {
            throw "The preview left its visible compact state (visible=$visible, width=$actualWidth, height=$actualHeight)."
        }
    }
} catch {
    $failure = $_.Exception.Message
} finally {
    if (!$process.HasExited) {
        $null = $process.CloseMainWindow()
        if (!$process.WaitForExit(3000)) {
            $process.Kill()
            $process.WaitForExit()
        }
    }
    $file.Dispose()
    $memory.Dispose()
    $id.Dispose()
    $process.Dispose()
}

if ($samples.Count -eq 0) { throw $failure }
$tolerance = 2.5
$end = $samples[$samples.Count - 1]
$cutoff = $end.Time - [Math]::Min(300, $Seconds)
$start = $samples | Where-Object { $_.Time -ge $cutoff - 0.5 } | Select-Object -First 1
$lastBytes = @($samples | Where-Object { $_.Time -ge $start.Time } | ForEach-Object Bytes | Sort-Object)
$middle = [int][Math]::Floor($lastBytes.Count / 2)
$median = if ($lastBytes.Count % 2) { $lastBytes[$middle] } else {
    ($lastBytes[$middle - 1] + $lastBytes[$middle]) / 2
}
$maxGap = 0.0
for ($i = 1; $i -lt $samples.Count; $i++) {
    $maxGap = [Math]::Max($maxGap, $samples[$i].Time - $samples[$i - 1].Time)
}
$notCompact = @($samples | Where-Object { !$_.Compact }).Count
$logicalCpus = [Environment]::ProcessorCount
$cpuDelta = $end.Cpu - $start.Cpu
$wallDelta = $end.Time - $start.Time
$duration = $end.Time - $samples[0].Time
$summary = [pscustomobject]@{
    requestedSeconds = $Seconds
    wallSeconds = $duration
    samples = $samples.Count
    maxSampleGapSeconds = $maxGap
    samplesNotCompact = $notCompact
    validIdleSeries = !$failure -and $notCompact -eq 0 -and $maxGap -le $tolerance -and $duration -ge $Seconds
    failure = $failure
    listenerVerified = $listenerVerified
    executableSha256 = $hash
    logicalCpus = $logicalCpus
    dpi = $dpi
    privateWorkingSetAtEndBytes = $end.Bytes
    medianBytesLastWindow = $median
    p95BytesLastWindow = $lastBytes[[int][Math]::Ceiling(0.95 * $lastBytes.Count) - 1]
    peakBytesLastWindow = $lastBytes[-1]
    peakBytesRun = ($samples | Measure-Object Bytes -Maximum).Maximum
    cpuSecondsLastWindow = $cpuDelta
    cpuWindowSeconds = $wallDelta
    cpuPercentOfMachineLastWindow = if ($wallDelta -gt 0) { 100 * $cpuDelta / ($logicalCpus * $wallDelta) }
}
$summary | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $directory.FullName 'summary.json')
$summary
if ($failure) { throw $failure }
