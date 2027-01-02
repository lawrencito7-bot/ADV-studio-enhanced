; Instalador de ADV Studio (Inno Setup). Lo arma el flujo de GitHub con: iscc installer\adv-studio.iss
; Instala por usuario, sin pedir administrador: así las actualizaciones tampoco lo piden.
#define Ver GetEnv("ADV_VERSION")
#if Ver == ""
  #define Ver "0.0.0"
#endif

[Setup]
AppId={{6B1B9E0E-5D0C-4B53-9C3F-7C0B6E2C51A7}
AppName=ADV Studio
AppVersion={#Ver}
AppPublisher=ADV Studio
AppPublisherURL=https://github.com/lawrencito7-bot/ADV-studio-enhanced
DefaultDirName={localappdata}\Programs\ADV Studio Rust
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\ADV-Studio.exe
OutputDir=..\dist
OutputBaseFilename=ADV-Studio-Rust-Setup
Compression=lzma2
SolidCompression=yes
DisableProgramGroupPage=yes
CloseApplications=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[InstallDelete]
; Una versión nueva puede traer otros módulos: no se mezclan con los de antes.
Type: filesandordirs; Name: "{app}\core"
Type: filesandordirs; Name: "{app}\data"

[Files]
Source: "..\dist\ADV-Studio-Rust\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{autoprograms}\ADV Studio"; Filename: "{app}\ADV-Studio.exe"
Name: "{autodesktop}\ADV Studio"; Filename: "{app}\ADV-Studio.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\ADV-Studio.exe"; Description: "{cm:LaunchProgram,ADV Studio}"; Flags: nowait postinstall skipifsilent
; Actualización desde el programa (instalación silenciosa): se vuelve a abrir solo.
Filename: "{app}\ADV-Studio.exe"; Flags: nowait; Check: EsActualizacion

[Code]
function EsActualizacion: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:ABRIR|no}') = 'si');
end;
