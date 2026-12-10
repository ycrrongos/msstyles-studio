# Start the local preview server (browser UI) for msstyles-studio.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\serve.ps1 [-Port 43130] [-File fixtures\aero-26100.msstyles]
param(
    [int]$Port = 43130,
    [string]$File = ''
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$exe = Join-Path $root 'target\debug\studio.exe'

if (-not (Test-Path $exe)) {
    Write-Host 'building studio-cli...'
    Push-Location $root
    try { cargo build --offline -p studio-cli } finally { Pop-Location }
}

$args = @('serve', '--port', $Port)
if ($File) { $args += $File }
Write-Host "starting http://127.0.0.1:$Port/"
Push-Location $root
try { & $exe @args } finally { Pop-Location }
