; Installer for the current user, with the x64 and the ARM64 app inside.
; ISCC packaging\installer.iss /DVersion=1.2.3 /DBuilt=<folder with x64 and arm64>
#ifndef Version
  #error Missing /DVersion
#endif
#ifndef Built
  #define Built "..\target\installer"
#endif

[Setup]
; Never change it: it is how Windows knows that it is the same app.
AppId={{6C0F3F0B-3C0E-4B7B-9C55-2F6B0C1D7A41}
AppName=HW Monitor
AppVersion={#Version}
AppVerName=HW Monitor {#Version}
AppPublisher=ezequias12
AppPublisherURL=https://github.com/ezequias12/HW-Monitor
AppSupportURL=https://github.com/ezequias12/HW-Monitor/issues
VersionInfoVersion={#Version}
; No administrator. The app keeps its settings beside it, so the folder has to
; be one where it can write.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\HW Monitor
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\hw-monitor.exe
UninstallDisplayName=HW Monitor
OutputDir={#Built}
OutputBaseFilename=HW-Monitor-Setup
Compression=lzma2/max
SolidCompression=yes
RestartApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "sensors"; Description: "Leer la temperatura del CPU Intel. Instala el driver firmado PawnIO y pide permiso de administrador."; Flags: unchecked; Check: not IsArm64 and not HasSensors

[Files]
Source: "{#Built}\x64\hw-monitor.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: not IsArm64
Source: "{#Built}\arm64\hw-monitor.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: IsArm64
Source: "{#Built}\x64\hw-sensors.exe"; DestDir: "{app}"; Flags: ignoreversion; Check: not IsArm64
Source: "..\instalar-sensores.bat"; DestDir: "{app}"; Flags: ignoreversion; Check: not IsArm64
Source: "..\scripts\install-sensors.ps1"; DestDir: "{app}\scripts"; Flags: ignoreversion; Check: not IsArm64
Source: "..\skins\*"; Excludes: "\local"; DestDir: "{app}\skins"; Flags: ignoreversion recursesubdirs
Source: "..\docs\crear-skin.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\docs\formato-skin.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\config.example.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}\licencias"; DestName: "HW-Monitor.txt"; Flags: ignoreversion
Source: "..\ui\fonts\OFL.txt"; DestDir: "{app}\licencias"; DestName: "Geist-Mono.txt"; Flags: ignoreversion
Source: "..\ui\icons\LICENSE.txt"; DestDir: "{app}\licencias"; DestName: "Iconos.txt"; Flags: ignoreversion
Source: "..\helper\modules\COPYING"; DestDir: "{app}\licencias"; DestName: "PawnIO-LGPL.txt"; Flags: ignoreversion
Source: "..\helper\modules\README.md"; DestDir: "{app}\licencias"; DestName: "PawnIO.md"; Flags: ignoreversion
Source: "{#Built}\Rust.txt"; DestDir: "{app}\licencias"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\HW Monitor"; Filename: "{app}\hw-monitor.exe"; WorkingDir: "{app}"; Comment: "Monitor de hardware y widgets de escritorio"

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\scripts\install-sensors.ps1"""; StatusMsg: "Instalando el lector de temperatura..."; Flags: runhidden; Tasks: sensors
Filename: "{app}\hw-monitor.exe"; Description: "Abrir HW Monitor"; Flags: nowait postinstall skipifsilent
; When the app updates itself.
Filename: "{app}\hw-monitor.exe"; Flags: nowait; Check: Reopen

[UninstallDelete]
Type: files; Name: "{app}\weather.json"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

function HasSensors: Boolean;
begin
  Result := FileExists(ExpandConstant('{commonpf}\HW Monitor\hw-sensors.exe'));
end;

function Reopen: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:OPEN|0}') = '1');
end;

{ The app lives in the tray, so closing its window does not end it. }
function QuitApp: Boolean;
var
  Code: Integer;
  App: String;
begin
  App := ExpandConstant('{app}\hw-monitor.exe');
  Result := True;
  if FileExists(App) then
    Result := Exec(App, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not QuitApp then
    Result := 'HW Monitor sigue abierto. Elegí Salir en el ícono de la bandeja y volvé a intentar.';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Code: Integer;
  Value, App: String;
begin
  App := ExpandConstant('{app}');
  if Step = usUninstall then
  begin
    QuitApp;
    { Not the one of another copy. }
    if RegQueryStringValue(HKCU, RunKey, 'HWMonitor', Value) and (Pos(Lowercase(App + '\'), Lowercase(Value)) > 0) then
      RegDeleteValue(HKCU, RunKey, 'HWMonitor');
    if HasSensors and not UninstallSilent then
      if MsgBox('¿Quitar también el lector de temperatura? Pide permiso de administrador.', mbConfirmation, MB_YESNO) = IDYES then
        Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'), '-NoProfile -ExecutionPolicy Bypass -File "' + App + '\scripts\install-sensors.ps1" -Uninstall', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  if (Step = usPostUninstall) and DirExists(App) and not UninstallSilent then
    if MsgBox('¿Borrar también tu configuración y las skins que agregaste?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(App, True, True, True);
end;
