# Compare the Rust decoder with the reference implementation (libmsstyle) on the
# local fixtures: class/part/state/property counts and every property value.
#
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\ref-dump\compare.ps1
# Requires: fixtures\*, refs\msstyleEditor, Rust toolchain, Roslyn csc.
$ErrorActionPreference = 'Stop'

$root = Resolve-Path "$PSScriptRoot\..\.."
$out = Join-Path $PSScriptRoot 'out'
New-Item -ItemType Directory -Force $out | Out-Null

$msvc = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207'
$sdk = 'C:\Program Files (x86)\Windows Kits\10'
$env:Path = "$msvc\bin\Hostx64\x64;$sdk\bin\10.0.26100.0\x64;$env:Path"
$env:LIB = "$msvc\lib\x64;$sdk\Lib\10.0.26100.0\um\x64;$sdk\Lib\10.0.26100.0\ucrt\x64"
$env:CARGO_NET_OFFLINE = 'true'

$fixtures = @('aero-26100', 'MaoyuNing', 'w7_aero')
$failures = 0

foreach ($name in $fixtures) {
    $file = Join-Path $root "fixtures\$name.msstyles"
    if (-not (Test-Path $file)) {
        Write-Host "[skip] $name (missing $file)"
        continue
    }

    $ErrorActionPreference = 'Continue'
    $refJson = & powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\build-and-run.ps1" -File $file 2>$null | Where-Object { $_ -match '^\{' }
    $refJson = ($refJson | Select-Object -Last 1)
    $ref = $refJson | ConvertFrom-Json
    $ErrorActionPreference = 'Stop'

    $rustJson = & cargo run --offline -q --manifest-path (Join-Path $root 'Cargo.toml') -p studio-cli -- inspect $file --json 2>$null
    $rust = $rustJson | ConvertFrom-Json

    $countFields = @('classes', 'classesWithProperties', 'parts', 'states', 'properties', 'colors', 'uniqueImages')
    $diffs = @()
    if ($ref.platform -ne $rust.platform) { $diffs += "platform: ref=$($ref.platform) rust=$($rust.platform)" }
    foreach ($field in @('classes', 'parts', 'states', 'numProperties')) {
        $rustField = if ($field -eq 'numProperties') { $rust.stats.properties } else { $rust.stats.$field }
        if ($ref.$field -ne $rustField) { $diffs += "${field}: ref=$($ref.$field) rust=$rustField" }
    }

    $rustTsv = Join-Path $out "props-$name-rust.tsv"
    & cargo run --offline -q --manifest-path (Join-Path $root 'Cargo.toml') -p studio-cli -- props $file --tsv $rustTsv 2>$null
    $refTsv = Join-Path $out "props-$name.tsv"
    $a = Get-Content $refTsv
    $b = Get-Content $rustTsv
    $diff = Compare-Object $a $b
    if ($diff.Count -gt 0) {
        $diffs += "property values: $($diff.Count) line(s) differ"
        $diff | Select-Object -First 5 | ForEach-Object { $diffs += "  $($_.InputObject)" }
    }

    if ($diffs.Count -eq 0) {
        Write-Host ("[ok]   {0}: {1} classes, {2} properties, {3} Tsv lines identical" -f $name, $rust.stats.classes, $rust.stats.properties, $a.Count)
    } else {
        $failures++
        Write-Host "[FAIL] $name"
        $diffs | ForEach-Object { Write-Host "       $_" }
    }
}

if ($failures -gt 0) {
    Write-Host "$failures fixture(s) differ from the reference implementation"
    exit 1
}
Write-Host 'all fixtures match the reference implementation'
