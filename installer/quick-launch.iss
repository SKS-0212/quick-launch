; Builds dist\quick-launch-windows-setup.exe with Inno Setup 6.
; Run scripts\package.ps1, which passes the version from Cargo.toml.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
; This ID is how Windows recognises an update of the same program. Never change it.
AppId={{6F1B7C1E-4E0A-4B7B-9C54-2A3D8F5E9B21}
AppName=Quick Launch
AppVersion={#AppVersion}
AppPublisher=SKS-0212
AppPublisherURL=https://github.com/SKS-0212/quick-launch
; Installs for the current user only, so no administrator password is needed.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Quick Launch
DisableDirPage=yes
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=quick-launch-windows-setup
SetupIconFile=quick-launch.ico
UninstallDisplayIcon={app}\quick-launch.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Asks to close a running copy before replacing or removing it.
AppMutex=QuickLaunchSingleInstance

[Tasks]
Name: startup; Description: "Start Quick Launch when I sign in to Windows"

[Files]
Source: "..\target\release\quick-launch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "quick-launch.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Quick Launch"; Filename: "{app}\quick-launch.exe"; IconFilename: "{app}\quick-launch.ico"

[Registry]
; The same entry the tray menu's "Start with Windows" uses.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "QuickLaunch"; ValueData: """{app}\quick-launch.exe"" --hidden"; Tasks: startup
; Removes it on uninstall, even if it was switched on from the tray menu.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "QuickLaunch"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\quick-launch.exe"; Description: "Open Quick Launch"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; The search list can be rebuilt. Settings and usage counts are kept.
Type: files; Name: "{userappdata}\quick-launch\cache.txt"
