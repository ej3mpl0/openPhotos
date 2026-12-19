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
VersionInfoDescription=OpenPhotos Setup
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
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; Flags: unchecked
Name: "register"; Description: "Add OpenPhotos to Open with and keep my current default apps"; Flags: unchecked

[InstallDelete]
; Retire only the unchanged documentation shipped in the 1.0.0 installer.
Type: files; Name: "{app}\LICENCIAS.txt"; Check: OriginalFile('LICENCIAS.txt', '1515B71FA1F2DAF12E0BAAAA6089F55962FEEB30DEB2DF0FAA439035679F3A35')
Type: files; Name: "{app}\CREDITOS.md"; Check: OriginalFile('CREDITOS.md', 'EDB2B7A8B0011DE3D449B8DC2A2DFA44BF4F54F63CD5901CF314EA1E0B797220')
Type: files; Name: "{app}\GUIA.md"; Check: OriginalFile('GUIA.md', 'F20E8874F94EF2EE0B4584DBBBD22D2DF6FF3706CA025FBC60B487F279E68470')
Type: files; Name: "{app}\PRIVACIDAD.md"; Check: OriginalFile('PRIVACIDAD.md', 'FB6BEF7DEFCDE26D9B6088F599B61E1B4EBB59428D4BBE390A3EDE291CF9293F')

[Files]
Source: "..\dist\OpenPhotos.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\CREDITS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\GUIDE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\OpenPhotos"; Filename: "{app}\OpenPhotos.exe"; Comment: "View photos and videos"; Check: not WizardNoIcons
Name: "{autodesktop}\OpenPhotos"; Filename: "{app}\OpenPhotos.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\OpenPhotos.exe"; Parameters: "--register"; Tasks: register; Flags: runhidden waituntilterminated
Filename: "{app}\OpenPhotos.exe"; Description: "Launch OpenPhotos"; Flags: postinstall nowait skipifsilent unchecked

[UninstallRun]
Filename: "{app}\OpenPhotos.exe"; Parameters: "--unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; Check: RegisteredHere; RunOnceId: "OpenPhotosRemoveHandlers"

[Code]
function OriginalFile(FileName, ExpectedHash: String): Boolean;
var
  Path: String;
begin
  Path := ExpandConstant('{app}\') + FileName;
  Result := FileExists(Path) and (CompareText(GetSHA256OfFile(Path), ExpectedHash) = 0);
end;

function RegisteredHere: Boolean;
var
  IconPath: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\OpenPhotos.Viewer\Capabilities',
    'ApplicationIcon', IconPath) and
    (CompareText(IconPath, '"' + ExpandConstant('{app}\OpenPhotos.exe') + '",0') = 0);
end;
