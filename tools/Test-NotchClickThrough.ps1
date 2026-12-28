[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class ZenlidClickProbeNative
{
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string className, string windowName);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);

    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);

    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr window, out Rect rect);

    [DllImport("user32.dll")]
    private static extern int GetWindowRgnBox(IntPtr window, out Rect rect);

    public static Rect WindowBounds(IntPtr window)
    {
        Rect rect;
        if (!GetWindowRect(window, out rect)) throw new InvalidOperationException("Could not read preview bounds.");
        return rect;
    }

    public static Rect RegionBounds(IntPtr window)
    {
        Rect rect;
        if (GetWindowRgnBox(window, out rect) == 0) throw new InvalidOperationException("Could not read preview region.");
        return rect;
    }
}
'@

if ([ZenlidClickProbeNative]::SetThreadDpiAwarenessContext([IntPtr](-4)) -eq [IntPtr]::Zero) {
    throw 'Could not use physical window coordinates.'
}

$windowClass = 'Zenlid.Preview'
$windowTitle = 'Zenlid Preview'
if ([ZenlidClickProbeNative]::FindWindow($windowClass, $windowTitle) -ne [IntPtr]::Zero) {
    throw 'Exit the existing Zenlid preview before starting the click-through probe.'
}

$exe = Join-Path $PSScriptRoot '../target/x86_64-pc-windows-msvc/release/zenlid.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Build the Windows release preview first.' }

$preview = $null
$probe = $null
try {
    $preview = Start-Process -FilePath $exe -ArgumentList '--idle-preview' -PassThru
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    $window = [IntPtr]::Zero
    do {
        if ($preview.HasExited) { throw 'The preview exited before its window appeared.' }
        $window = [ZenlidClickProbeNative]::FindWindow($windowClass, $windowTitle)
        if ($window -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 25 }
    } while ($window -eq [IntPtr]::Zero -and $deadline.ElapsedMilliseconds -lt 6000)
    if ($window -eq [IntPtr]::Zero) { throw 'The preview window did not appear.' }
    if (![ZenlidClickProbeNative]::IsWindowVisible($window)) {
        Write-Host 'Waiting for the notch to become visible. A borderless foreground window covering the primary monitor can hide it. Press Ctrl+C to cancel.'
        do {
            if ($preview.HasExited) { throw 'The preview exited while waiting for it to become visible.' }
            Start-Sleep -Milliseconds 500
        } until ([ZenlidClickProbeNative]::IsWindowVisible($window))
    }

    $bounds = [ZenlidClickProbeNative]::WindowBounds($window)
    $region = [ZenlidClickProbeNative]::RegionBounds($window)
    $probe = New-Object System.Windows.Forms.Form
    $probe.Text = 'Zenlid Click-Through Probe'
    $probe.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
    $probe.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
    $probe.AutoScaleMode = [System.Windows.Forms.AutoScaleMode]::None
    $probe.ShowInTaskbar = $false
    $probe.TopMost = $false
    $probe.BackColor = [Drawing.Color]::FromArgb(30, 36, 40)
    $probe.Bounds = [Drawing.Rectangle]::new($bounds.Left, $bounds.Top, $bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)

    $counts = [ordered]@{ 'left corner' = 0; 'lower left' = 0; 'bottom center' = 0; 'lower right' = 0; 'right corner' = 0 }
    $status = New-Object System.Windows.Forms.Label
    $status.Name = 'ClickCounts'
    $status.Size = [Drawing.Size]::new($region.Right - $region.Left - 24, 48)
    $status.ForeColor = [Drawing.Color]::White
    $status.Location = [Drawing.Point]::new($region.Left + 12, $region.Bottom + 72)
    $probe.Controls.Add($status)

    $targets = @(
        @{ Name = 'left corner'; Text = 'LC'; X = $region.Left + 2; Y = $region.Bottom - 2; Color = [Drawing.Color]::LimeGreen },
        @{ Name = 'lower left'; Text = 'BL'; X = $region.Left + 20; Y = $region.Bottom + 14; Color = [Drawing.Color]::DodgerBlue },
        @{ Name = 'bottom center'; Text = 'BC'; X = [int](($region.Left + $region.Right) / 2); Y = $region.Bottom + 14; Color = [Drawing.Color]::Gold },
        @{ Name = 'lower right'; Text = 'BR'; X = $region.Right - 20; Y = $region.Bottom + 14; Color = [Drawing.Color]::Orange },
        @{ Name = 'right corner'; Text = 'RC'; X = $region.Right - 2; Y = $region.Bottom - 2; Color = [Drawing.Color]::HotPink }
    )

    $refreshStatus = {
        $status.Text = 'Click counts: ' + (($counts.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join '  ')
    }
    foreach ($target in $targets) {
        $button = New-Object System.Windows.Forms.Button
        $button.Name = $target.Text
        $button.Text = $target.Text
        $button.Size = [Drawing.Size]::new(24, 24)
        $button.Location = [Drawing.Point]::new($target.X - 12, $target.Y - 12)
        $button.BackColor = $target.Color
        $button.ForeColor = [Drawing.Color]::Black
        $name = $target.Name
        $clickHandler = {
            $counts[$name]++
            & $refreshStatus
        }.GetNewClosure()
        $button.Add_Click($clickHandler)
        $probe.Controls.Add($button)
    }

    $instructions = New-Object System.Windows.Forms.Label
    $instructions.AutoSize = $true
    $instructions.ForeColor = [Drawing.Color]::White
    $instructions.Text = 'Click each marker through the notch. Close probe when done.'
    $instructions.Location = [Drawing.Point]::new($region.Left + 12, $region.Bottom + 42)
    $probe.Controls.Add($instructions)

    $finish = New-Object System.Windows.Forms.Button
    $finish.Text = 'Finish'
    $finish.Size = [Drawing.Size]::new(80, 28)
    $finish.Location = [Drawing.Point]::new($region.Right - 90, $region.Bottom + 128)
    $finish.Add_Click({ $probe.Close() })
    $probe.Controls.Add($finish)

    & $refreshStatus
    [System.Windows.Forms.Application]::Run($probe)
    foreach ($name in $counts.Keys) { Write-Output ("{0}: {1}" -f $name, $counts[$name]) }
} finally {
    if ($probe -and !$probe.IsDisposed) { $probe.Dispose() }
    if ($preview -and !$preview.HasExited) { Stop-Process -Id $preview.Id -Force }
}
