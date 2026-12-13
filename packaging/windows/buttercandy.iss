; The Windows installer, for Inno Setup 6.3 or later. It puts buttercandy in
; the user's own programs folder (%LOCALAPPDATA%\Programs\buttercandy, so no
; administrator is asked for), adds it to the Start menu and, if asked, to
; the desktop, and lists it under Installed apps, where it can be removed.
;
; .github/scripts/windows_installer.ps1 runs the compiler:
;
;   iscc /DAppVersion=1.2.3 /DFileVersion=1.2.3 /DAsset=windows-amd64
;        /DExe=<buttercandy.exe> /DIcon=<buttercandy.ico> /DPublisher=<owner>
;        /O<output folder> packaging\windows\buttercandy.iss
;
; The installed copy keeps itself up to date like any other (src/update/):
; it replaces buttercandy.exe where it is, and then corrects the version in
; the entry this installer wrote (src/update/listing.rs), which is found by
; the AppId below. Never change the AppId: a later installer would no longer
; find the copy it is replacing, and would install a second one beside it.

#ifndef AppVersion
  #error AppVersion is not set: the version, as buttercandy --version says it
#endif
#ifndef FileVersion
  #error FileVersion is not set: the version's numbers alone, as in 1.2.3
#endif
#ifndef Asset
  #error Asset is not set: windows-amd64 or windows-arm64
#endif
#ifndef Exe
  #error Exe is not set: the buttercandy.exe to install
#endif
#ifndef Icon
  #error Icon is not set: the icon file (.github/scripts/windows_icon.sh)
#endif
#ifndef Publisher
  #error Publisher is not set: the publisher the winget manifest names
#endif

; An x64 build also runs on ARM64 Windows, which emulates it; an ARM64 build
; runs nowhere else.
#if Asset == "windows-amd64"
  #define Architecture "x64compatible"
#elif Asset == "windows-arm64"
  #define Architecture "arm64"
#else
  #error Asset must be windows-amd64 or windows-arm64
#endif

[Setup]
AppId={{D3D44DC2-FEAD-47BA-A931-5E17B79E1ADA}
AppName=buttercandy
AppVersion={#AppVersion}
; The name alone: Installed apps shows the version in its own column, and
; winget matches the package by this name.
AppVerName=buttercandy
AppPublisher={#Publisher}
AppPublisherURL=https://github.com/ptweezy/buttercandy
AppSupportURL=https://github.com/ptweezy/buttercandy/issues
AppUpdatesURL=https://github.com/ptweezy/buttercandy/releases
VersionInfoVersion={#FileVersion}
VersionInfoDescription=buttercandy installer
DefaultDirName={autopf}\buttercandy
; For this user alone, where the built-in updater can replace the program.
PrivilegesRequired=lowest
ArchitecturesAllowed={#Architecture}
ArchitecturesInstallIn64BitMode={#Architecture}
MinVersion=10.0
DisableProgramGroupPage=yes
OutputBaseFilename=buttercandy-{#Asset}-setup
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\buttercandy.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Installing over a running copy closes it, and leaves it closed.
CloseApplications=yes
RestartApplications=no

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "buttercandy.exe"; Flags: ignoreversion
Source: "{#Icon}"; DestDir: "{app}"; DestName: "buttercandy.ico"; Flags: ignoreversion

[Tasks]
; A box on the wizard's Additional Tasks page. It starts unticked, so the
; desktop gets a shortcut only when someone asks for one: a silent install,
; as winget's is, adds none unless it is run with /MERGETASKS=desktopicon.
; Installing over a copy keeps what was chosen the time before.
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Icons]
Name: "{autoprograms}\buttercandy"; Filename: "{app}\buttercandy.exe"; IconFilename: "{app}\buttercandy.ico"
Name: "{autodesktop}\buttercandy"; Filename: "{app}\buttercandy.exe"; IconFilename: "{app}\buttercandy.ico"; Tasks: desktopicon

[Registry]
; Lets Run (Win+R) and `start buttercandy` find the program by name.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\buttercandy.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\buttercandy.exe"; Flags: uninsdeletekey

[Run]
; Offered on the last page; never when installing silently, as winget does.
Filename: "{app}\buttercandy.exe"; Description: "{cm:LaunchProgram,buttercandy}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; What the built-in updater leaves beside the program until its next run.
Type: filesandordirs; Name: "{app}\.buttercandy-update-*"
