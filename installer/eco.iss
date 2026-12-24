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
// It is asked over its local address: running an old eco.exe would start it instead of closing it.
procedure QuitEco;
var Http: Variant;
begin
  try
    Http := CreateOleObject('WinHttp.WinHttpRequest.5.1');
    Http.SetTimeouts(1000, 1000, 2000, 2000);
    Http.Open('POST', 'http://127.0.0.1:47810/api/app?quit=1', False);
    Http.SetRequestHeader('X-Caixa', '1');
    Http.Send('');
    Sleep(1500);
  except
    // not running
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  QuitEco;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
  begin
    QuitEco;
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Eco');
  end;
end;
