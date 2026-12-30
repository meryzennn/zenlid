# Builds the installer, a portable ZIP and their SHA-256 list in target\dist.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
Push-Location $root
try {
    cargo build --locked --workspace --release --target $target
    if ($LASTEXITCODE) { throw 'The build failed.' }

    $output = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
    $built = Join-Path $output "$target\release"
    $dist = Join-Path $root 'target\dist'
    $files = Join-Path $dist 'Zenlid'
    Remove-Item -Recurse -Force $dist -ErrorAction SilentlyContinue
    New-Item -ItemType Directory $files | Out-Null
    foreach ($name in 'zenlid.exe', 'zenlid-settings.exe', 'zenlid-hook.exe') {
        Copy-Item (Join-Path $built $name) $files
    }
    Copy-Item LICENSE (Join-Path $files 'LICENSE.txt')
    Copy-Item THIRD-PARTY.txt $files

    $setup = Join-Path $dist 'Zenlid-Setup.exe'
    $contents = Get-ChildItem $files | ForEach-Object { '"{0}"' -f $_.FullName }
    $pack = Start-Process (Join-Path $built 'zenlid-setup.exe') -Wait -PassThru `
        -ArgumentList (@('--pack', ('"{0}"' -f $setup)) + $contents)
    if ($pack.ExitCode) { throw 'Packing failed.' }
    Compress-Archive $files (Join-Path $dist 'Zenlid-Portable.zip')

    Get-ChildItem $dist -File | Get-FileHash -Algorithm SHA256 | ForEach-Object {
        '{0}  {1}' -f $_.Hash.ToLower(), (Split-Path $_.Path -Leaf)
    } | Set-Content -Encoding ascii (Join-Path $dist 'SHA256SUMS.txt')
    Get-ChildItem $dist -File | Format-Table Name, Length
} finally {
    Pop-Location
}
