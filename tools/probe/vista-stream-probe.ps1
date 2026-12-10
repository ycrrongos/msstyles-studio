<#
.SYNOPSIS
  Vista+ 属性流的独立交叉验证器（PowerShell 实现，不依赖 Rust 解析器）。
.DESCRIPTION
  严格按 8 字节对齐从偏移 0 顺序解析 VARIANT/NORMAL，不做逐字节重同步。
  用于验证 Rust 解析器的计数是否正确，也用于确认流结构假设。
  规则取自 msstyleEditor 的 libmsstyle（PropertyHeader / PropertyStream），MIT。
  带边界校验：payload 为负或越界视为无效位置，游标只前进不后退，并有迭代上限。
.EXAMPLE
  .\vista-stream-probe.ps1 -Path C:\path\aero.msstyles
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Path
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\pe-walk.ps1"

$res = Get-PeResources -Path $Path
$variant = $res.Rows | Where-Object { $_.Type -eq 'VARIANT' } | Select-Object -First 1
if (-not $variant) { throw "没有 VARIANT 资源" }
$data = Get-ResourceData -Res $res -Row $variant
$cmap = Get-CmapClasses -Res $res
$len = $data.Length

Write-Host "file            : $Path"
Write-Host "stream bytes    : $len"
Write-Host "classes (CMAP)  : $($cmap.Count)"

$INTLIST = 211; $COLORLIST = 240; $STRING = 201
$FILENAME = 206; $FILENAME_LITE = 243; $DISKSTREAM = 213; $FONT = 210
$INT = 202; $SIZE = 207; $ENUM = 200; $HIGHCONTRAST = 241
$BOOLTYPE = 203; $COLOR = 204; $POSITION = 208; $RECTTYPE = 209; $MARGINS = 205
$fixed8 = @($INT, $SIZE, $ENUM, $HIGHCONTRAST, $BOOLTYPE, $COLOR, $POSITION)
$fixed16 = @($RECTTYPE, $MARGINS)
$headerOnly = @($FILENAME, $FILENAME_LITE, $DISKSTREAM, $FONT)
$dynamic = @($INTLIST, $COLORLIST, $STRING)

$cur = 0
$props = 0; $colors = 0; $imgProps = 0
$maxClass = -1; $minClass = 999999
$invalid = 0; $skipped = 0; $shortFlagNonZero = 0
$firstInvalid = -1; $badPayload = 0
$byType = @{}
$imgIds = New-Object System.Collections.Generic.HashSet[int]
$classIds = New-Object System.Collections.Generic.HashSet[int]
$badClassIds = New-Object System.Collections.Generic.HashSet[int]
$iter = 0
$maxIter = $len * 4

while ($cur -lt $len - 31 -and $iter -lt $maxIter) {
  $iter++
  $nameID = [BitConverter]::ToInt32($data, $cur)
  $typeID = [BitConverter]::ToInt32($data, $cur + 4)
  $classID = [BitConverter]::ToInt32($data, $cur + 8)
  $partID = [BitConverter]::ToInt32($data, $cur + 12)
  $stateID = [BitConverter]::ToInt32($data, $cur + 16)
  $shortFlag = [BitConverter]::ToInt32($data, $cur + 20)
  $size = [BitConverter]::ToInt32($data, $cur + 28)

  $valid = ($partID -ge 0 -and $partID -le 199) -and
           ($stateID -ge 0 -and $stateID -le 199) -and
           ($classID -ge 0 -and $classID -le 500) -and
           ($typeID -ge 200 -and $typeID -lt 401)
  if ($valid) {
    $special = ($nameID -eq $typeID) -and ($typeID -in @($COLOR, $FONT, $DISKSTREAM, 214))
    if (-not $special -and ($nameID -lt 401 -or $nameID -gt 25000)) { $valid = $false }
  }

  if (-not $valid) {
    if ($firstInvalid -lt 0) { $firstInvalid = $cur }
    $invalid++; $skipped++; $cur++
    continue
  }

  $payload = 0
  if ($dynamic -contains $typeID) { $payload = $size }
  elseif ($headerOnly -contains $typeID) { $payload = 0 }
  elseif ($fixed8 -contains $typeID) { $payload = if ($shortFlag -eq 0) { 8 } else { 0 } }
  elseif ($fixed16 -contains $typeID) { $payload = if ($shortFlag -eq 0) { 16 } else { 0 } }
  else { $payload = if ($shortFlag -eq 0) { $size } else { 0 } }

  $next = $cur + 32 + $payload
  $rem = $next % 8
  if ($rem -ne 0) { $next = $next + (8 - $rem) }

  if ($payload -lt 0 -or $next -le $cur -or $next -gt $len) {
    $badPayload++
    if ($firstInvalid -lt 0) { $firstInvalid = $cur }
    $invalid++; $skipped++; $cur++
    continue
  }

  $props++
  if ($typeID -eq $COLOR) { $colors++ }
  if ($typeID -in @($FILENAME, $FILENAME_LITE, $DISKSTREAM)) { $imgProps++; [void]$imgIds.Add($shortFlag) }
  if ($classID -gt $maxClass) { $maxClass = $classID }
  if ($classID -lt $minClass) { $minClass = $classID }
  [void]$classIds.Add($classID)
  if ($classID -ge $cmap.Count) { [void]$badClassIds.Add($classID) }
  if ($shortFlag -ne 0) { $shortFlagNonZero++ }
  if ($byType.ContainsKey($typeID)) { $byType[$typeID]++ } else { $byType[$typeID] = 1 }

  $cur = $next
}

Write-Host ""
Write-Host "props parsed      : $props"
Write-Host "color props (204) : $colors"
Write-Host "image props       : $imgProps   unique resource ids: $($imgIds.Count)"
Write-Host "classID range     : $minClass .. $maxClass   distinct: $($classIds.Count)"
Write-Host "classID >= classes: $($badClassIds.Count)"
Write-Host "shortFlag != 0    : $shortFlagNonZero"
Write-Host "invalid positions : $invalid   bytes skipped: $skipped   first at: $firstInvalid"
Write-Host "bad payloads      : $badPayload"
Write-Host "iterations        : $iter   (cap $maxIter)"
Write-Host "final cursor      : $cur / $len   leftover: $($len - $cur)"
Write-Host ""
Write-Host "--- type histogram (typeID : count) ---"
$byType.GetEnumerator() | Sort-Object Name | ForEach-Object { Write-Host ('{0,5} : {1}' -f $_.Key, $_.Value) }
