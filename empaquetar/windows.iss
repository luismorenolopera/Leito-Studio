; Instalador de Windows, solo para el usuario: no pide permisos de administrador.
; iscc /DVersion=0.1.0 /DPrograma=carpeta-con-el-exe empaquetar\windows.iss
[Setup]
AppId={{7C1E0B52-6E0B-4C55-9B7D-1E170CA7A5D1}
AppName=Leito Studio
AppVersion={#Version}
AppPublisher=Luis Moreno
AppPublisherURL=https://luismorenolopera.github.io/Leito-Studio/
DefaultDirName={autopf}\Leito Studio
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=Leito_Studio-{#Version}-windows-x64-instalador
SetupIconFile=..\recursos\leito.ico
UninstallDisplayIcon={app}\Leito Studio.exe
WizardStyle=modern
ChangesAssociations=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "{#Programa}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Leito Studio"; Filename: "{app}\Leito Studio.exe"
Name: "{autodesktop}\Leito Studio"; Filename: "{app}\Leito Studio.exe"; Tasks: escritorio

[Registry]
Root: HKA; Subkey: "Software\Classes\.leito"; ValueType: string; ValueData: "LeitoStudio.Proyecto"; Flags: uninsdeletevalue
; La extensión de antes de la versión 0.3.
Root: HKA; Subkey: "Software\Classes\.guacha"; ValueType: string; ValueData: "LeitoStudio.Proyecto"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\LeitoStudio.Proyecto"; ValueType: string; ValueData: "Proyecto de Leito Studio"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\LeitoStudio.Proyecto\DefaultIcon"; ValueType: string; ValueData: "{app}\Leito Studio.exe,0"
Root: HKA; Subkey: "Software\Classes\LeitoStudio.Proyecto\shell\open\command"; ValueType: string; ValueData: """{app}\Leito Studio.exe"" ""%1"""

[Run]
Filename: "{app}\Leito Studio.exe"; Description: "{cm:LaunchProgram,Leito Studio}"; Flags: nowait postinstall skipifsilent
