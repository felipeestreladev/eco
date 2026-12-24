; Eco installer (Inno Setup 6). Per user: no administrator rights needed.
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{7E1B5C1A-4F1E-4D53-9C0B-ECO0AUDIO001}
AppName=Eco
AppVersion={#Version}
AppPublisher=felipeestreladev
AppPublisherURL=https://felipeestreladev.github.io/eco/
DefaultDirName={localappdata}\Programs\Eco
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=EcoSetup
SetupIconFile=..\app\assets\eco.ico
UninstallDisplayIcon={app}\eco.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "autostart"; Description: "Iniciar o Eco com o Windows"
Name: "desktop"; Description: "Criar atalho na área de trabalho"; Flags: unchecked

[Files]
Source: "..\app\target\x86_64-pc-windows-msvc\release\eco.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Eco"; Filename: "{app}\eco.exe"
Name: "{autodesktop}\Eco"; Filename: "{app}\eco.exe"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Eco"; ValueData: """{app}\eco.exe"" --boot"; Tasks: autostart

[Run]
Filename: "{app}\eco.exe"; Description: "Abrir o Eco"; Flags: nowait postinstall skipifsilent

[Code]
// A running copy is asked to quit, so it restores the PC's sound before being replaced or removed.
procedure QuitEco(Exe: String);
var Code: Integer;
begin
  if FileExists(Exe) then
    Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  QuitEco(ExpandConstant('{app}\eco.exe'));
  QuitEco(ExpandConstant('{localappdata}\Eco\eco.exe'));
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
  begin
    QuitEco(ExpandConstant('{app}\eco.exe'));
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Eco');
  end;
end;
