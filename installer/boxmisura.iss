; Installer di BoxMisura per Windows (Inno Setup 6).
; Compilato automaticamente da GitHub Actions:
;   iscc /DAppVersion=0.1.0 installer\boxmisura.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{5B0E7C1A-3D64-4F0B-9E27-C81A6B52D9F4}
AppName=BoxMisura
AppVersion={#AppVersion}
AppVerName=BoxMisura {#AppVersion}
AppPublisher=Marco's Box
AppPublisherURL=https://www.marcosbox.com
AppSupportURL=https://github.com/marcogiannini/boxmisura/issues
AppUpdatesURL=https://github.com/marcogiannini/boxmisura/releases
DefaultDirName={autopf}\BoxMisura
DefaultGroupName=BoxMisura
DisableProgramGroupPage=yes
; Installazione per l'utente corrente senza permessi di amministratore,
; oppure per tutti gli utenti se si sceglie nella finestra iniziale.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\LICENSE
SetupIconFile=..\assets\boxmisura.ico
UninstallDisplayIcon={app}\BoxMisura.exe
UninstallDisplayName=BoxMisura
OutputDir=..\dist
OutputBaseFilename=BoxMisura-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
VersionInfoVersion={#AppVersion}
VersionInfoCompany=Marco's Box
VersionInfoDescription=BoxMisura Setup

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\boxmisura.exe"; DestDir: "{app}"; DestName: "BoxMisura.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\BoxMisura"; Filename: "{app}\BoxMisura.exe"
Name: "{autodesktop}\BoxMisura"; Filename: "{app}\BoxMisura.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\BoxMisura.exe"; Description: "{cm:LaunchProgram,BoxMisura}"; Flags: nowait postinstall
