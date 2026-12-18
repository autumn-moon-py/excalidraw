#Requires -Version 7.0
<#
.SYNOPSIS
  在 Windows 上构建自包含的跑团地图命令行工具包。

.DESCRIPTION
  仅构建机需要 Dart SDK 3.x 与 Rust 工具链；产物目录内 mapgen.exe 与 wb.exe
  均为原生可执行文件，运行时不依赖 Dart SDK、Rust、网络或系统字体。
  产物布局：
    <OutDir>\mapgen.exe
    <OutDir>\wb.exe
    <OutDir>\SKILL.md
    <OutDir>\examples\example_inn.json

.EXAMPLE
  pwsh -File skills\trpg-map-drawing\pack\build-windows.ps1
  pwsh -File skills\trpg-map-drawing\pack\build-windows.ps1 -OutDir D:\dist\trpg-map-win
#>
param(
  [string]$OutDir = (Join-Path $PSScriptRoot "..\dist\trpg-map-win")
)

$ErrorActionPreference = "Stop"

$SkillDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$RepoRoot = (Resolve-Path (Join-Path $SkillDir "..\..")).Path
$Scaffold = Join-Path $SkillDir "scaffold"
$WbDir = Join-Path $RepoRoot "tools\wb"

foreach ($cmd in @("dart", "cargo")) {
  if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) {
    throw "未找到 $cmd。构建机需安装 Dart SDK 3.x 与 Rust 工具链，运行时不需要。"
  }
}

$OutDir = [IO.Path]::GetFullPath($OutDir)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "[1/4] 编译 mapgen.exe"
Push-Location $Scaffold
try {
  & dart pub get
  if ($LASTEXITCODE -ne 0) { throw "dart pub get 失败" }
  $mapgen = Join-Path $OutDir "mapgen.exe"
  & dart compile exe bin/mapgen.dart -o $mapgen
  if ($LASTEXITCODE -ne 0) { throw "dart compile exe 失败" }
} finally {
  Pop-Location
}

Write-Host "[2/4] 编译 wb.exe"
Push-Location $WbDir
try {
  & cargo build --release --locked
  if ($LASTEXITCODE -ne 0) { throw "cargo build 失败" }
  $wbSrc = Join-Path $WbDir "target\release\wb.exe"
  if (-not (Test-Path $wbSrc)) { throw "未找到 wb 构建产物: $wbSrc" }
  Copy-Item $wbSrc (Join-Path $OutDir "wb.exe") -Force
} finally {
  Pop-Location
}

Write-Host "[3/4] 汇总运行文件"
Copy-Item (Join-Path $SkillDir "SKILL.md") (Join-Path $OutDir "SKILL.md") -Force
$ExamplesDir = Join-Path $OutDir "examples"
New-Item -ItemType Directory -Force -Path $ExamplesDir | Out-Null
$plan = Join-Path $ExamplesDir "example_inn.json"
Copy-Item (Join-Path $Scaffold "plans\example_inn.json") $plan -Force

Write-Host "[4/4] 冒烟测试"
$SmokeDir = Join-Path $OutDir ".smoke"
Remove-Item -Recurse -Force $SmokeDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $SmokeDir | Out-Null
try {
  $base = Join-Path $SmokeDir "example_inn"
  & (Join-Path $OutDir "mapgen.exe") $plan -o $base
  if ($LASTEXITCODE -ne 0) { throw "mapgen 冒烟测试失败" }
  & (Join-Path $OutDir "wb.exe") build "$base.json" -o "$base.excalidraw" --force | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "wb build 冒烟测试失败" }
  $result = (& (Join-Path $OutDir "wb.exe") validate "$base.excalidraw" --compact | Out-String)
  if ($LASTEXITCODE -ne 0) { throw "wb validate 冒烟测试失败" }
  if ($result -notmatch '"ok":true') { throw "wb validate 未返回 ok: true: $result" }
} finally {
  Remove-Item -Recurse -Force $SmokeDir -ErrorAction SilentlyContinue
}

Write-Host "完成: $OutDir"
Write-Host "  mapgen.exe  wb.exe  SKILL.md  examples\example_inn.json"
