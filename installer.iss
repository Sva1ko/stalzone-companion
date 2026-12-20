[Setup]
AppId={{5FBA392E-FF20-44DA-88F4-C9B5FC235404}
AppName=STALZONE Companion
AppVersion=0.2.2
DefaultDirName={localappdata}\Programs\STALZONE Companion
DefaultGroupName=STALZONE Companion
OutputDir=output
OutputBaseFilename=STALZONE-Companion-Setup
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\stalzone-companion.exe
WizardStyle=modern
SetupIconFile=assets\companion.ico
CloseApplications=yes

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"

[Files]
Source: "dist\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\STALZONE Companion"; Filename: "{app}\stalzone-companion.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\STALZONE Companion"; Filename: "{app}\stalzone-companion.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\stalzone-companion.exe"; Description: "Запустить STALZONE Companion"; Flags: nowait postinstall skipifsilent
