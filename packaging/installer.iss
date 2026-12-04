; YOUlauncher's installer (Inno Setup 6), built by packaging\release.ps1 from the portable folder
; (dist\YOUlauncher-portable-<version>): the programs go to %LOCALAPPDATA%\Programs\YOUlauncher (no
; administrator rights: the official launcher's "Java" bridge writes its configuration beside it),
; the Rust 26.3 engine to the installed data folder (%APPDATA%\YOUlauncher\horizon\builds).
; Uninstalling removes the programs only: instances, worlds and settings stay.

#ifndef AppVersion
  #define AppVersion "1.0.1"
#endif
#ifndef SourceDir
  #define SourceDir "..\dist\YOUlauncher-portable-" + AppVersion
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{23CDEFCB-40F8-40DC-9880-5794AFDAA7AB}
AppName=YOUlauncher
AppVersion={#AppVersion}
AppVerName=YOUlauncher {#AppVersion}
AppPublisher=YOUlauncher
AppPublisherURL=https://github.com/B-loom/YOUlauncher
AppSupportURL=https://github.com/B-loom/YOUlauncher/issues
AppUpdatesURL=https://github.com/B-loom/YOUlauncher/releases
DefaultDirName={localappdata}\Programs\YOUlauncher
DefaultGroupName=YOUlauncher
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=YOUlauncher-setup-{#AppVersion}
SetupIconFile=..\assets\icons\youlauncher.ico
UninstallDisplayIcon={app}\YOUlauncher.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
LicenseFile=..\LICENSE

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
; The programs, licences and documents (the portable marker and data stay out: this copy is installed).
Source: "{#SourceDir}\*"; DestDir: "{app}"; Excludes: "portable.txt,data,youlauncher-bridge.json"; Flags: ignoreversion recursesubdirs createallsubdirs
; The Rust 26.3 engine, in the installed data folder (a newer one replaces it).
Source: "{#SourceDir}\data\horizon\builds\*"; DestDir: "{userappdata}\YOUlauncher\horizon\builds"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\YOUlauncher"; Filename: "{app}\YOUlauncher.exe"
Name: "{autodesktop}\YOUlauncher"; Filename: "{app}\YOUlauncher.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\YOUlauncher.exe"; Description: "{cm:LaunchProgram,YOUlauncher}"; Flags: nowait postinstall skipifsilent
