#ifndef ProductVersion
  #error Run tools\installer.ps1 after tools\build.ps1
#endif

[Setup]
AppId={{139CC01C-9D76-40A8-9171-3548774AE410}
AppName=OpenPhotos
AppVersion={#ProductVersion}
AppPublisher=Ejemplo
AppPublisherURL=https://github.com/ej3mpl0/openPhotos
AppSupportURL=https://github.com/ej3mpl0/openPhotos/issues
AppUpdatesURL=https://github.com/ej3mpl0/openPhotos/releases
VersionInfoCompany=Ejemplo
VersionInfoProductName=OpenPhotos
VersionInfoDescription=Instalador de OpenPhotos
VersionInfoVersion={#ProductVersion}.0
MinVersion=10.0.19041
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\OpenPhotos
DisableProgramGroupPage=yes
AllowNoIcons=yes
WizardStyle=modern dynamic
WizardSmallImageFile=..\dist\OpenPhotos-150.png
SetupIconFile=..\dist\openphotos.ico
UninstallDisplayName=OpenPhotos
UninstallDisplayIcon={app}\OpenPhotos.exe
ChangesAssociations=yes
RestartApplications=no
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=OpenPhotos-Setup-{#ProductVersion}-x64

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el &escritorio"; Flags: unchecked
Name: "register"; Description: "Mostrar OpenPhotos en «Abrir con» sin cambiar las aplicaciones predeterminadas"; Flags: unchecked

[Files]
Source: "..\dist\OpenPhotos.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENCIAS.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\CREDITOS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\GUIA.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\PRIVACIDAD.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\OpenPhotos"; Filename: "{app}\OpenPhotos.exe"; Comment: "Ver fotos y vídeos"; Check: not WizardNoIcons
Name: "{autodesktop}\OpenPhotos"; Filename: "{app}\OpenPhotos.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\OpenPhotos.exe"; Parameters: "--register"; Tasks: register; Flags: runhidden waituntilterminated
Filename: "{app}\OpenPhotos.exe"; Description: "Abrir OpenPhotos"; Flags: postinstall nowait skipifsilent unchecked

[UninstallRun]
Filename: "{app}\OpenPhotos.exe"; Parameters: "--unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; Check: RegisteredHere; RunOnceId: "OpenPhotosRemoveHandlers"

[Code]
function RegisteredHere: Boolean;
var
  IconPath: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\OpenPhotos.Viewer\Capabilities',
    'ApplicationIcon', IconPath) and
    (CompareText(IconPath, '"' + ExpandConstant('{app}\OpenPhotos.exe') + '",0') = 0);
end;
