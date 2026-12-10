# Start the local preview server (browser UI) for msstyles-studio.
# Release build on purpose: a debug render costs ~2 s per pointer event,
# release is ~60 ms for a full scene.
#
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\serve.ps1 [-Port 43130] [-File fixtures\aero-26100.msstyles]
param(
    [int]$Port = 43130,
    [string]$File = ''
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$exe = Join-Path $root 'target\release\studio.exe'

if (-not (Test-Path $exe)) {
    Write-Host 'building studio-cli (release)...'
    Push-Location $root
    try { cargo build --offline --release -p studio-cli } finally { Pop-Location }
}

$args = @('serve', '--port', $Port)
if ($File) { $args += $File }
Write-Host "starting http://127.0.0.1:$Port/ (release build)"
Push-Location $root
try { & $exe @args } finally { Pop-Location }
