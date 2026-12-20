[Setup]
AppId={{5FBA392E-FF20-44DA-88F4-C9B5FC235404}
AppName=STALZONE Companion
AppVersion=0.2.2
DefaultDirName={localappdata}\Programs\STALZONE Companion
DefaultGroupName=STALZONE Companion
UsePreviousAppDir=yes
DisableProgramGroupPage=yes
OutputDir=output
OutputBaseFilename=STALZONE-Companion-Update
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\stalzone-companion.exe
WizardStyle=modern
SetupIconFile=assets\companion.ico
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "dist\stalzone-companion.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "dist\data\*"; DestDir: "{app}\data"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "dist\licenses\EXBO-LICENSE.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "dist\licenses\THIRD_PARTY.md"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Run]
Filename: "{app}\stalzone-companion.exe"; Description: "Запустить STALZONE Companion"; Flags: nowait postinstall skipifsilent

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Target: String;
begin
  Target := ExpandConstant('{app}');
  if not FileExists(Target + '\stalzone-companion.exe') then
    Result := 'Установленная версия STALZONE Companion не найдена. Выберите папку программы или используйте полный установщик.'
  else if not FileExists(Target + '\models\ggml-base.bin') then
    Result := 'В установленной версии отсутствует основная голосовая модель. Используйте полный установщик.'
  else if not FileExists(Target + '\tts\piper.exe') or
          not FileExists(Target + '\tts\male.onnx') or
          not FileExists(Target + '\tts\female.onnx') then
    Result := 'Не найдены компоненты голосового помощника. Для этой версии нужен полный установщик.'
  else
    Result := '';
end;
