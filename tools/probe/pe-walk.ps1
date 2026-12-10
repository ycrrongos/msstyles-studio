<#
.SYNOPSIS
  极简 PE 资源遍历器，用于读取 .msstyles 的资源目录（只读，不修改文件）。

.DESCRIPTION
  直接解析 PE 头与资源目录三层（类型 / 名称 / 语言），不依赖任何外部工具。
  既可当命令行用（-Path ... -Mode Summary|Classes|Json），
  也可被其他脚本点源引用：参数名带 PeWalk 前缀，点源时不会覆盖调用方的 $Path / $Mode / $OutFile。

.EXAMPLE
  .\pe-walk.ps1 -Path C:\path\aero.msstyles -Mode Summary
.EXAMPLE
  . .\pe-walk.ps1
  $res = Get-PeResources -Path C:\path\aero.msstyles
#>
[CmdletBinding()]
param(
  [Alias('Path')][string]$PeWalkPath,
  [Alias('Mode')][ValidateSet('Summary', 'Classes', 'Json', 'None')][string]$PeWalkMode = 'Summary',
  [Alias('OutFile')][string]$PeWalkOutFile
)

function Get-PeResources {
  param([Parameter(Mandatory = $true)][string]$Path)

  $b = [IO.File]::ReadAllBytes($Path)
  $e = [BitConverter]::ToInt32($b, 0x3C)
  if ([BitConverter]::ToUInt32($b, $e) -ne 0x00004550) { throw "不是 PE 文件: $Path" }
  $nSec = [BitConverter]::ToUInt16($b, $e + 6)
  $optSize = [BitConverter]::ToUInt16($b, $e + 20)
  $opt = $e + 24
  $magic = [BitConverter]::ToUInt16($b, $opt)
  $ddOff = if ($magic -eq 0x20b) { 112 } else { 96 }
  $resRVA = [BitConverter]::ToInt32($b, $opt + $ddOff + 16)

  $secBase = $opt + $optSize
  $secs = @()
  for ($i = 0; $i -lt $nSec; $i++) {
    $o = $secBase + $i * 40
    $secs += [pscustomobject]@{
      Name = [Text.Encoding]::ASCII.GetString($b, $o, 8).TrimEnd([char]0)
      VS   = [BitConverter]::ToInt32($b, $o + 8)
      VA   = [BitConverter]::ToInt32($b, $o + 12)
      RS   = [BitConverter]::ToInt32($b, $o + 16)
      PR   = [BitConverter]::ToInt32($b, $o + 20)
    }
  }

  function Convert-Rva {
    param([int]$Rva)
    foreach ($s in $secs) {
      $span = [Math]::Max($s.VS, $s.RS)
      if ($Rva -ge $s.VA -and $Rva -lt ($s.VA + $span)) { return $s.PR + ($Rva - $s.VA) }
    }
    return -1
  }

  $resOff = Convert-Rva $resRVA
  if ($resOff -lt 0) { throw "资源目录 RVA 无法映射: $resRVA" }

  $rows = New-Object System.Collections.ArrayList
  function Walk-Dir {
    param([int]$DirOff, [string[]]$Parent, [bool[]]$NamedFlags)
    $total = [BitConverter]::ToUInt16($b, $DirOff + 12) + [BitConverter]::ToUInt16($b, $DirOff + 14)
    for ($i = 0; $i -lt $total; $i++) {
      $eo = $DirOff + 16 + $i * 8
      $nf = [BitConverter]::ToUInt32($b, $eo)
      $df = [BitConverter]::ToUInt32($b, $eo + 4)
      $isNamed = ($nf -band 0x80000000) -ne 0
      if ($isNamed) {
        $no = $resOff + ($nf -band 0x7FFFFFFF)
        $len = [BitConverter]::ToUInt16($b, $no)
        $nm = [Text.Encoding]::Unicode.GetString($b, $no + 2, $len * 2)
      } else {
        $nm = [string]$nf
      }
      if (($df -band 0x80000000) -ne 0) {
        Walk-Dir ($resOff + ($df -band 0x7FFFFFFF)) ($Parent + @($nm)) ($NamedFlags + @($isNamed))
      } else {
        $de = $resOff + $df
        [void]$rows.Add([pscustomobject]@{
          Type        = $Parent[0]
          Name        = $Parent[1]
          TypeIsNamed = $NamedFlags[0]
          NameIsNamed = $NamedFlags[1]
          Lang        = $nm
          Rva         = [BitConverter]::ToInt32($b, $de)
          Size        = [BitConverter]::ToInt32($b, $de + 4)
          CodePage    = [BitConverter]::ToInt32($b, $de + 8)
        })
      }
    }
  }
  Walk-Dir $resOff @() @()

  $lastEnd = 0
  foreach ($s in $secs) { $lastEnd = [Math]::Max($lastEnd, $s.PR + $s.RS) }
  $overlay = $b.Length - $lastEnd
  $sigMagic = $null
  if ($b.Length -ge 16) { $sigMagic = [BitConverter]::ToUInt32($b, $b.Length - 16) }

  return [pscustomobject]@{
    Path           = $Path
    Bytes          = $b
    FileLength     = $b.Length
    Machine        = [BitConverter]::ToUInt16($b, $e + 4)
    IsPe32Plus     = ($magic -eq 0x20b)
    Sections       = $secs
    Rows           = $rows
    OverlayBytes   = $overlay
    SignatureMagic = $sigMagic   # 0x84692426 表示文件尾带 msstyles 签名头
  }
}

function Get-ResourceData {
  param($Res, $Row)
  $off = -1
  foreach ($s in $Res.Sections) {
    $span = [Math]::Max($s.VS, $s.RS)
    if ($Row.Rva -ge $s.VA -and $Row.Rva -lt ($s.VA + $span)) { $off = $s.PR + ($Row.Rva - $s.VA); break }
  }
  if ($off -lt 0) { throw "RVA 无法映射: $($Row.Rva)" }
  $buf = New-Object byte[] $Row.Size
  [Array]::Copy($Res.Bytes, $off, $buf, 0, $Row.Size)
  return $buf
}

function Get-CmapClasses {
  param($Res, [int]$Index = 0)
  $cmaps = @($Res.Rows | Where-Object { $_.Type -eq 'CMAP' })
  if ($cmaps.Count -eq 0) { return @() }
  $row = $cmaps[[Math]::Min($Index, $cmaps.Count - 1)]
  $data = Get-ResourceData -Res $Res -Row $row
  $txt = [Text.Encoding]::Unicode.GetString($data)
  $names = New-Object System.Collections.ArrayList
  $sb = New-Object Text.StringBuilder
  foreach ($ch in $txt.ToCharArray()) {
    if ($ch -eq [char]0) {
      if ($sb.Length -gt 0) { [void]$names.Add($sb.ToString()); [void]$sb.Clear() }
    } else { [void]$sb.Append($ch) }
  }
  if ($sb.Length -gt 0) { [void]$names.Add($sb.ToString()) }
  return $names.ToArray()
}

function Get-ResourceInventory {
  param($Res)
  return @($Res.Rows | ForEach-Object { "{0}|{1}|{2}|{3}" -f $_.Type, $_.Name, $_.Lang, $_.Size } | Sort-Object)
}

if ($PeWalkPath) {
  $res = Get-PeResources -Path $PeWalkPath
  switch ($PeWalkMode) {
    'Summary' {
      "file      : $PeWalkPath"
      "length    : $($res.FileLength)  machine=0x{0:x4}  pe32+={1}" -f $res.Machine, $res.IsPe32Plus
      "overlay   : $($res.OverlayBytes) bytes  signatureMagic=0x{0:x8}" -f $res.SignatureMagic
      "entries   : $($res.Rows.Count)"
      $res.Rows | Group-Object Type | Sort-Object Count -Descending | ForEach-Object {
        "{0,-18} {1,6}" -f $_.Name, $_.Count
      }
    }
    'Classes' {
      $cls = Get-CmapClasses -Res $res
      if ($PeWalkOutFile) { $cls | Set-Content -LiteralPath $PeWalkOutFile -Encoding UTF8; "wrote $($cls.Count) classes -> $PeWalkOutFile" }
      else { $cls }
    }
    'Json' {
      $obj = [ordered]@{
        path      = $PeWalkPath
        length    = $res.FileLength
        overlay   = $res.OverlayBytes
        signature = ("0x{0:x8}" -f $res.SignatureMagic)
        entries   = @($res.Rows | ForEach-Object {
          [ordered]@{ type = $_.Type; name = $_.Name; lang = $_.Lang; size = $_.Size; typeNamed = $_.TypeIsNamed; nameNamed = $_.NameIsNamed }
        })
      }
      $json = $obj | ConvertTo-Json -Depth 6
      if ($PeWalkOutFile) { $json | Set-Content -LiteralPath $PeWalkOutFile -Encoding UTF8; "wrote -> $PeWalkOutFile" } else { $json }
    }
  }
}
