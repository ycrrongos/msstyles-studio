<#
.SYNOPSIS
  写回路线实测：复制原文件 + Win32 UpdateResource 局部替换资源，验证结构完整性。
.DESCRIPTION
  不修改原文件。步骤：
    1. 读原文件的资源清单与若干资源字节
    2. 复制到 out/，用 BeginUpdateResource / UpdateResource / EndUpdateResource：
       - VARIANT/NORMAL 原样写回（最大的资源，验证整块替换）
       - 两张大小相同的 IMAGE 互换内容（验证图片替换）
    3. 重新解析并核对：资源清单（类型/名称/语言/大小）一致、CMAP 类数一致、
       未触及资源（AMAP）字节一致、被替换的图片确实互换、PE 可作为数据文件加载
  未验证：uxtheme 是否接受改写后的文件（需要把主题应用到系统，属 M5）。
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Path,
  [string]$OutDir = "$PSScriptRoot\out"
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\pe-walk.ps1"

$csharp = @'
using System;
using System.Runtime.InteropServices;

public static class ResApi
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr BeginUpdateResource(string pFileName, bool bDeleteExistingResources);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool UpdateResource(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, IntPtr lpData, uint cbData);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool UpdateResource(IntPtr hUpdate, string lpType, string lpName, ushort wLanguage, IntPtr lpData, uint cbData);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool UpdateResource(IntPtr hUpdate, string lpType, IntPtr lpName, ushort wLanguage, IntPtr lpData, uint cbData);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool UpdateResource(IntPtr hUpdate, IntPtr lpType, string lpName, ushort wLanguage, IntPtr lpData, uint cbData);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool EndUpdateResource(IntPtr hUpdate, bool fDiscard);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr LoadLibraryEx(string lpFileName, IntPtr hFile, uint dwFlags);

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool FreeLibrary(IntPtr hModule);

    private static IntPtr Pin(byte[] data)
    {
        IntPtr buf = Marshal.AllocHGlobal(data.Length);
        Marshal.Copy(data, 0, buf, data.Length);
        return buf;
    }

    public static bool WriteNamed(IntPtr h, string type, string name, ushort lang, byte[] data)
    {
        IntPtr buf = Pin(data);
        try { return UpdateResource(h, type, name, lang, buf, (uint)data.Length); }
        finally { Marshal.FreeHGlobal(buf); }
    }

    public static bool WriteNamedId(IntPtr h, string type, int nameId, ushort lang, byte[] data)
    {
        IntPtr buf = Pin(data);
        try { return UpdateResource(h, type, (IntPtr)nameId, lang, buf, (uint)data.Length); }
        finally { Marshal.FreeHGlobal(buf); }
    }

    public static bool WriteIdNamed(IntPtr h, int typeId, string name, ushort lang, byte[] data)
    {
        IntPtr buf = Pin(data);
        try { return UpdateResource(h, (IntPtr)typeId, name, lang, buf, (uint)data.Length); }
        finally { Marshal.FreeHGlobal(buf); }
    }

    public static bool WriteById(IntPtr h, int typeId, int nameId, ushort lang, byte[] data)
    {
        IntPtr buf = Pin(data);
        try { return UpdateResource(h, (IntPtr)typeId, (IntPtr)nameId, lang, buf, (uint)data.Length); }
        finally { Marshal.FreeHGlobal(buf); }
    }
}
'@
Add-Type -TypeDefinition $csharp -Language CSharp

function Write-Row {
  param([IntPtr]$Handle, $Row, [byte[]]$Data)
  $lang = [uint16]$Row.Lang
  if ($Row.TypeIsNamed -and $Row.NameIsNamed) { return [ResApi]::WriteNamed($Handle, $Row.Type, $Row.Name, $lang, $Data) }
  if ($Row.TypeIsNamed) { return [ResApi]::WriteNamedId($Handle, $Row.Type, [int]$Row.Name, $lang, $Data) }
  if ($Row.NameIsNamed) { return [ResApi]::WriteIdNamed($Handle, [int]$Row.Type, $Row.Name, $lang, $Data) }
  return [ResApi]::WriteById($Handle, [int]$Row.Type, [int]$Row.Name, $lang, $Data)
}

function Get-Sha {
  param([byte[]]$Data)
  $sha = [Security.Cryptography.SHA256]::Create()
  try { return [BitConverter]::ToString($sha.ComputeHash($Data)).Replace('-', '').ToLowerInvariant() }
  finally { $sha.Dispose() }
}

function Find-Row {
  param($Res, [string]$Type, [string]$Name)
  return $Res.Rows | Where-Object { $_.Type -eq $Type -and $_.Name -eq $Name } | Select-Object -First 1
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$res = Get-PeResources -Path $Path
$before = Get-ResourceInventory -Res $res
$cmapBefore = (Get-CmapClasses -Res $res).Count

$variant = $res.Rows | Where-Object { $_.Type -eq 'VARIANT' } | Select-Object -First 1
$amap = $res.Rows | Where-Object { $_.Type -eq 'AMAP' } | Select-Object -First 1
$images = @($res.Rows | Where-Object { $_.Type -eq 'IMAGE' })
if ($images.Count -lt 2) { throw "IMAGE 资源不足两个，无法测试替换" }
$group = $images | Group-Object Size | Where-Object { $_.Count -ge 2 } | Sort-Object { [int]$_.Name } | Select-Object -First 1
if ($group) { $imgA = $group.Group[0]; $imgB = $group.Group[1] }
else { $imgA = $images[0]; $imgB = $images[1] }

$variantBytes = if ($variant) { Get-ResourceData -Res $res -Row $variant } else { $null }
$amapBytes = if ($amap) { Get-ResourceData -Res $res -Row $amap } else { $null }
$bytesA = Get-ResourceData -Res $res -Row $imgA
$bytesB = Get-ResourceData -Res $res -Row $imgB

$work = Join-Path $OutDir ('probe-' + (Split-Path $Path -Leaf))
Copy-Item -LiteralPath $Path -Destination $work -Force

$h = [ResApi]::BeginUpdateResource($work, $false)
if ($h -eq [IntPtr]::Zero) { throw "BeginUpdateResource 失败: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }
$okV = $true; $okA = $true; $okB = $true
try {
  if ($variant) { $okV = Write-Row -Handle $h -Row $variant -Data $variantBytes }
  $okA = Write-Row -Handle $h -Row $imgA -Data $bytesB
  $okB = Write-Row -Handle $h -Row $imgB -Data $bytesA
}
finally {
  $okE = [ResApi]::EndUpdateResource($h, $false)
}

$res2 = Get-PeResources -Path $work
$after = Get-ResourceInventory -Res $res2
$cmapAfter = (Get-CmapClasses -Res $res2).Count
$diff = @(Compare-Object -ReferenceObject $before -DifferenceObject $after)

$variantAfter = if ($variant) { Get-ResourceData -Res $res2 -Row (Find-Row $res2 'VARIANT' $variant.Name) } else { $null }
$amapAfter = if ($amap) { Get-ResourceData -Res $res2 -Row (Find-Row $res2 'AMAP' $amap.Name) } else { $null }
$dataA2 = Get-ResourceData -Res $res2 -Row (Find-Row $res2 'IMAGE' $imgA.Name)
$dataB2 = Get-ResourceData -Res $res2 -Row (Find-Row $res2 'IMAGE' $imgB.Name)

$mod = [ResApi]::LoadLibraryEx($work, [IntPtr]::Zero, 0x22)
$peLoads = ($mod -ne [IntPtr]::Zero)
if ($peLoads) { [void][ResApi]::FreeLibrary($mod) }

$report = [ordered]@{
  source              = $Path
  workCopy            = $work
  fileLengthBefore    = $res.FileLength
  fileLengthAfter     = $res2.FileLength
  overlayBefore       = $res.OverlayBytes
  overlayAfter        = $res2.OverlayBytes
  signatureMagicBefore = ("0x{0:x8}" -f $res.SignatureMagic)
  signatureMagicAfter  = ("0x{0:x8}" -f $res2.SignatureMagic)
  entriesBefore       = $before.Count
  entriesAfter        = $after.Count
  inventoryDiffCount  = $diff.Count
  inventoryDiffs      = @($diff | Select-Object -First 10 | ForEach-Object { "{0} {1}" -f $_.SideIndicator, $_.InputObject })
  cmapClassesBefore   = $cmapBefore
  cmapClassesAfter    = $cmapAfter
  writesOk            = [ordered]@{ variant = $okV; imageA = $okA; imageB = $okB; endUpdate = $okE }
  variantIdentical    = ($null -ne $variantBytes) -and ((Get-Sha $variantBytes) -eq (Get-Sha $variantAfter))
  amapIdentical       = ($null -ne $amapBytes) -and ((Get-Sha $amapBytes) -eq (Get-Sha $amapAfter))
  swappedPair         = [ordered]@{ a = $imgA.Name; b = $imgB.Name; size = $imgA.Size }
  imageSwapped        = ((Get-Sha $dataA2) -eq (Get-Sha $bytesB)) -and ((Get-Sha $dataB2) -eq (Get-Sha $bytesA))
  peLoadsAsDataFile   = $peLoads
  notVerified         = @('uxtheme 是否接受改写后的文件（需应用主题，M5）', '属性流语义是否仍可被 msstyleEditor 解析（需 M1 解析器）')
}

$reportPath = Join-Path $OutDir ('writeback-' + [IO.Path]::GetFileNameWithoutExtension($Path) + '.json')
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $reportPath -Encoding UTF8

"{0}" -f (Split-Path $Path -Leaf)
"  entries {0} -> {1}, inventory diffs={2}" -f $before.Count, $after.Count, $diff.Count
"  cmap classes {0} -> {1}" -f $cmapBefore, $cmapAfter
"  variant identical={0}  amap identical={1}  images swapped={2}" -f $report.variantIdentical, $report.amapIdentical, $report.imageSwapped
"  pe loads as data file={0}  overlay {1} -> {2}  sig {3} -> {4}" -f $peLoads, $res.OverlayBytes, $res2.OverlayBytes, $report.signatureMagicBefore, $report.signatureMagicAfter
"  report -> $reportPath"
