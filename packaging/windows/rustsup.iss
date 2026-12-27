; Per-user installer: no administrator rights needed.
[Setup]
AppId={{7C0A2E54-9B3D-4E8A-A6F1-2D5B8C4E91A7}
AppName=Rustsup
AppVersion=1.0.0
AppPublisher=basudev
AppComments=A fork of ZapFast
DefaultDirName={localappdata}\Programs\Rustsup
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=Rustsup-Setup
SetupIconFile=zapfast.ico
UninstallDisplayIcon={app}\Rustsup.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"

[Files]
Source: "..\..\target\release\zapfast.exe"; DestDir: "{app}"; DestName: "Rustsup.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Rustsup"; Filename: "{app}\Rustsup.exe"
Name: "{autodesktop}\Rustsup"; Filename: "{app}\Rustsup.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Rustsup.exe"; Description: "Open Rustsup"; Flags: nowait postinstall skipifsilent
