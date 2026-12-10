<#
.SYNOPSIS
  导出 msstyleEditor 的数据表：收集类名 → 编译导出器 → 生成 tables.json
.DESCRIPTION
  导出器与 libmsstyle 整个目录一起编译（Animation/TimingFunction 依赖 StyleProperty 等类型）。
  需要一个支持 C# 6+ 的 csc：默认用 Microsoft.Net.Compilers.Toolset 的 net472 csc.exe。
.EXAMPLE
  .\build-and-run.ps1 -Sources @('C:\path\aero.msstyles','C:\path\theme.msstyles')
#>
[CmdletBinding()]
param(
  [string[]]$Sources,
  [string]$LibMsstyle = 'C:\NaOS\msstyles-studio\refs\msstyleEditor\libmsstyle',
  [string]$Csc = 'C:\NaOS\QingChenWindows\tools\roslyn\tasks\net472\csc.exe',
  [string]$OutDir = "$PSScriptRoot\out"
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\..\probe\pe-walk.ps1"

if (-not (Test-Path $Csc)) { throw "找不到 Roslyn csc：$Csc（可用 -Csc 指定 Microsoft.Net.Compilers.Toolset 里的 csc.exe）" }
if (-not (Test-Path $LibMsstyle)) { throw "找不到 libmsstyle 源码：$LibMsstyle" }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# 1) 收集真实主题里的类名（CMAP），去重后作为 classParts 的输入
$classesFile = Join-Path $OutDir 'classes.txt'
if ($Sources -and $Sources.Count -gt 0) {
  $all = New-Object System.Collections.Generic.HashSet[string]
  foreach ($s in $Sources) {
    if (-not (Test-Path $s)) { Write-Warning "跳过不存在的文件: $s"; continue }
    $res = Get-PeResources -Path $s
    $cls = Get-CmapClasses -Res $res
    Write-Host ("{0}: {1} classes" -f (Split-Path $s -Leaf), $cls.Count)
    foreach ($c in $cls) { [void]$all.Add($c) }
  }
  $sorted = @($all | Sort-Object)
  $sorted | Set-Content -LiteralPath $classesFile -Encoding UTF8
  Write-Host "classes.txt: $($sorted.Count) unique classes"
}

# 2) 编译导出器（libmsstyle 整目录一起编）
$srcs = @("$PSScriptRoot\ExportTables.cs") + @(Get-ChildItem -LiteralPath $LibMsstyle -Recurse -Filter '*.cs' | ForEach-Object { $_.FullName })
$exe = Join-Path $OutDir 'ExportTables.exe'
$cscOut = & $Csc /nologo /target:exe "/out:$exe" /langversion:latest /codepage:65001 /warn:0 /r:System.Drawing.dll /r:System.Windows.Forms.dll $srcs 2>&1
if ($LASTEXITCODE -ne 0) {
  $cscOut | ForEach-Object { Write-Host $_ }
  throw "编译失败 (exit $LASTEXITCODE)"
}
Write-Host "compiled $($srcs.Count) sources"

# 3) 运行
$outJson = Join-Path $OutDir 'tables.json'
$runOut = & $exe $classesFile $outJson 2>&1
if ($LASTEXITCODE -ne 0) {
  $runOut | ForEach-Object { Write-Host $_ }
  throw "导出失败 (exit $LASTEXITCODE)"
}
$runOut | ForEach-Object { Write-Host $_ }
