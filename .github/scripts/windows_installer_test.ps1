# Install buttercandy with its installer, check what that left, and remove it.
#
#   windows_installer_test.ps1 -Setup <buttercandy-...-setup.exe> -Version 1.2.3 -Publisher <owner>
#                              [-Program <buttercandy.exe>]
#
# It installs the way winget does (silently, for this user), so a failure
# here is one Microsoft's checks of the winget package would meet. With
# Program, the program the installer leaves must be that file, byte for byte:
# an installer holds the very program that is the bare download. It leaves
# the machine as it found it. Do not run it where buttercandy is installed:
# it would remove that copy.
param(
  [Parameter(Mandatory)][string]$Setup,
  [Parameter(Mandatory)][string]$Version,
  [Parameter(Mandatory)][string]$Publisher,
  [string]$Program
)
$ErrorActionPreference = 'Stop'

# The entry under Installed apps: the AppId of packaging/windows/buttercandy.iss.
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{D3D44DC2-FEAD-47BA-A931-5E17B79E1ADA}_is1'
$folder = Join-Path $env:LOCALAPPDATA 'Programs\buttercandy'
$exe = Join-Path $folder 'buttercandy.exe'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\buttercandy.lnk'
$temp = [IO.Path]::GetTempPath()
$log = Join-Path $temp 'buttercandy-setup.log'

if (Test-Path -LiteralPath $entry) {
  throw 'buttercandy is already installed here; this test would remove it'
}

# Run a program to its end and fail unless it exits with 0.
function Invoke-ToEnd([string]$What, [string]$File, [string[]]$Arguments) {
  $process = Start-Process -FilePath $File -ArgumentList $Arguments -Wait -PassThru
  if ($process.ExitCode -ne 0) {
    if (Test-Path $log) { Get-Content $log | Select-Object -Last 60 }
    throw "$What exited with $($process.ExitCode)"
  }
}

# Wait up to half a minute for something to become true.
function Wait-Until([string]$What, [scriptblock]$Test) {
  for ($i = 0; $i -lt 60; $i++) {
    if (& $Test) { return }
    Start-Sleep -Milliseconds 500
  }
  throw "after 30 seconds, still not true: $What"
}

# The switches winget passes an Inno Setup installer.
Invoke-ToEnd 'the installer' (Resolve-Path $Setup).Path @(
  '/SP-', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$log`"")

if (-not (Test-Path $exe)) { throw "$exe was not installed" }
if (-not (Test-Path (Join-Path $folder 'buttercandy.ico'))) { throw 'the icon was not installed' }
if (-not (Test-Path $shortcut)) { throw "there is no Start menu entry at $shortcut" }

# The installed program starts, and is the version it should be. Piping its
# output is what makes PowerShell wait for a program that has no console.
$reported = "$(& $exe --version | Out-String)".Trim()
if ($LASTEXITCODE -ne 0 -or $reported -ne "buttercandy $Version") {
  throw "the installed program said '$reported' (exit code $LASTEXITCODE), not 'buttercandy $Version'"
}

if ($Program) {
  $installed = (Get-FileHash $exe -Algorithm SHA256).Hash
  $given = (Get-FileHash $Program -Algorithm SHA256).Hash
  if ($installed -ne $given) {
    throw "the installer left a program with SHA-256 $installed, but $Program has $given"
  }
}

# What Installed apps shows, and winget matches the package by.
$listed = Get-ItemProperty -LiteralPath $entry
$expected = @{
  DisplayName    = 'buttercandy'
  DisplayVersion = $Version
  Publisher      = $Publisher
}
foreach ($name in $expected.Keys) {
  if ($listed.$name -ne $expected[$name]) {
    throw "Installed apps has $name '$($listed.$name)', not '$($expected[$name])'"
  }
}
# The folder is how an update knows the entry is its own (src/update/listing.rs).
if ("$($listed.InstallLocation)".TrimEnd('\') -ne $folder) {
  throw "Installed apps has the program in '$($listed.InstallLocation)', not '$folder'"
}
Write-Host "installed: $reported, listed as $($listed.DisplayName) $($listed.DisplayVersion) by $($listed.Publisher)"

# Installing again over it, as an upgrade does, must work too.
Invoke-ToEnd 'the installer, run a second time' (Resolve-Path $Setup).Path @(
  '/SP-', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$log`"")

# Removing it takes everything away again. The uninstaller finishes its work
# from a copy of itself, which may outlive the program that was started.
$uninstaller = (Get-ItemProperty -LiteralPath $entry).QuietUninstallString
if (-not $uninstaller) { throw 'Installed apps has no way to remove buttercandy silently' }
Invoke-ToEnd 'the uninstaller' (Join-Path $folder 'unins000.exe') @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
Wait-Until 'the program folder is gone' { -not (Test-Path $folder) }
Wait-Until 'the Installed apps entry is gone' { -not (Test-Path -LiteralPath $entry) }
Wait-Until 'the Start menu entry is gone' { -not (Test-Path $shortcut) }
Write-Host 'removed: nothing is left behind'
