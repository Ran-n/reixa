<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/02 09:12:32.079628
+ Revised: 	2026/12/24 18:21:18.962685
#>

# Builds the Windows setup (installer) with Inno Setup 6, into a folder, under the name reixa-asset-name gives:
#   packaging\windows\build-installer.ps1
#   packaging\windows\build-installer.ps1 -Binary target\x86_64-pc-windows-msvc\release\reixa.exe -OutputDir dist
# The version comes from Cargo.toml. The setup installs that exe under the name reixa.exe, for all users (or for
# one, when its dialog is told so): it is the same binary as the portable release. Relative paths are taken from the
# repository root. Needs Inno Setup 6 (winget install JRSoftware.InnoSetup), on PATH or where its installer puts it.

param(
    [string]$Binary = 'target\release\reixa.exe',
    [string]$OutputDir = 'dist'
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
. (Join-Path $root 'scripts\release-common.ps1')
Set-Location $root

function Find-InnoCompiler {
    $command = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) { return $candidate }
    }
    throw 'Inno Setup 6 was not found. Install it with: winget install JRSoftware.InnoSetup (or choco install innosetup)'
}

$exe = Resolve-FullPath -Root $root -Path $Binary
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "no exe at $exe; build it first: cargo build --release --locked -p reixa"
}
$outDir = Resolve-FullPath -Root $root -Path $OutputDir
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$version = Get-AppVersion
# Windows' file version takes only numbers: a pre-release suffix stays out of it.
$numeric = ($version -split '[-+]')[0]
$name = Get-AssetName -Form setup
# ISCC adds .exe itself, so it gets the name without it.
$outputName = [System.IO.Path]::GetFileNameWithoutExtension($name)
$compiler = Find-InnoCompiler

Write-Host "Building $name (Reixa $version) with $compiler"
& $compiler "/DAppVersion=$version" "/DNumericVersion=$numeric" "/DOutputName=$outputName" "/DOutputDir=$outDir" "/DSourceExe=$exe" (Join-Path $PSScriptRoot 'reixa.iss') | Out-Host
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed with exit code $LASTEXITCODE" }

$installer = Join-Path $outDir $name
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
    throw "Inno Setup finished, but $installer isn't there"
}
Write-Output $installer
