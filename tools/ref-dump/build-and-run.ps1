# Build and run the reference dumper (libmsstyle, MIT).
# Requires Roslyn csc (borrowed from QingChenWindows\tools\roslyn) and .NET Framework 4.x.
# Keep this file ASCII-only: Windows PowerShell 5.1 misreads non-BOM UTF-8.
param(
    [Parameter(Mandatory = $true)][string]$File,
    [string]$OutDir = ''
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
if ([string]::IsNullOrEmpty($OutDir)) { $OutDir = Join-Path $PSScriptRoot 'out' }
$lib = Join-Path $root 'refs\msstyleEditor\libmsstyle'
$csc = 'C:\NaOS\QingChenWindows\tools\roslyn\tasks\net472\csc.exe'

if (-not (Test-Path $csc)) { throw "csc.exe not found: $csc" }
if (-not (Test-Path $lib)) { throw "missing libmsstyle sources: $lib (clone refs/msstyleEditor first)" }
if (-not (Test-Path $File)) { throw "theme file not found: $File" }

New-Item -ItemType Directory -Force $OutDir | Out-Null
$exe = Join-Path $OutDir 'Dump.exe'

$sources = @(Get-ChildItem $lib -Filter *.cs -File | ForEach-Object { $_.FullName })
$sources += Join-Path $PSScriptRoot 'Dump.cs'

& $csc /nologo /target:exe /platform:anycpu /langversion:7.3 /out:$exe `
    /r:System.dll /r:System.Core.dll /r:System.Drawing.dll /r:System.Data.dll /r:System.Xml.dll `
    @sources
if ($LASTEXITCODE -ne 0) { throw "csc failed with exit code $LASTEXITCODE" }

$name = [IO.Path]::GetFileNameWithoutExtension($File)
$tsv = Join-Path $OutDir ("props-$name.tsv")
& $exe $File $tsv
if ($LASTEXITCODE -ne 0) { throw "Dump failed with exit code $LASTEXITCODE" }
