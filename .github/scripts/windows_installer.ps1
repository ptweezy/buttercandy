# Build the Windows installer of one build with Inno Setup.
#
#   windows_installer.ps1 -Version 1.2.3 -Asset windows-amd64 -Exe <buttercandy.exe>
#                         -Icon <buttercandy.ico> -Publisher <owner> -OutDir <folder>
#
# Writes <folder>\buttercandy-<asset>-setup.exe from
# packaging/windows/buttercandy.iss. Exe is the program to install (the
# signed one, on a release that signs), Icon comes from windows_icon.sh, and
# Publisher is the name Installed apps shows, which must be the one the
# winget manifest names (winget_manifests.sh) for winget to match the two.
# GitHub's Windows runners come with Inno Setup; elsewhere, install it first.
param(
  [Parameter(Mandatory)][string]$Version,
  [Parameter(Mandatory)][ValidateSet('windows-amd64', 'windows-arm64')][string]$Asset,
  [Parameter(Mandatory)][string]$Exe,
  [Parameter(Mandatory)][string]$Icon,
  [Parameter(Mandatory)][string]$Publisher,
  [Parameter(Mandatory)][string]$OutDir
)
$ErrorActionPreference = 'Stop'

$script = (Resolve-Path (Join-Path $PSScriptRoot '..\..\packaging\windows\buttercandy.iss')).Path
$exePath = (Resolve-Path $Exe).Path
$iconPath = (Resolve-Path $Icon).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outPath = (Resolve-Path $OutDir).Path

# The compiler, from the PATH or from where Inno Setup 6 installs itself.
$iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
  $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}
if (-not $iscc) {
  throw 'Inno Setup 6 is not installed: ISCC.exe was not found'
}

# The file's own version resource takes numbers only: a build between
# releases, 1.2.3-dev, is 1.2.3 there.
$numbers = ($Version -split '-')[0]
if ($numbers -notmatch '^\d+\.\d+\.\d+$') {
  throw "'$Version' is not a version"
}

& $iscc "/DAppVersion=$Version" "/DFileVersion=$numbers" "/DAsset=$Asset" `
  "/DExe=$exePath" "/DIcon=$iconPath" "/DPublisher=$Publisher" "/O$outPath" $script
if ($LASTEXITCODE -ne 0) {
  throw "ISCC failed with exit code $LASTEXITCODE"
}

$setup = Join-Path $outPath "buttercandy-$Asset-setup.exe"
if (-not (Test-Path $setup)) {
  throw "ISCC did not write $setup"
}
Write-Host "built $setup ($((Get-Item $setup).Length) bytes)"
