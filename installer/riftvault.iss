; RiftVault - Inno Setup 6 script
; Per-user install (no admin), x64 applications, one desktop shortcut.
; Requires Inno Setup 6.3+ for the x64compatible architecture identifiers.
; Installs the Tauri desktop executable and the CLI.
;
; Build from the repository root with:
;   iscc /DMyAppVersion=0.1.0 /Odist installer\riftvault.iss
; or run scripts\build-release.ps1 (it stages the binaries and passes the version).

#define MyAppName "RiftVault"
#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif
; Stable AppId: never change it, or upgrades and uninstall entries break.
#define MyAppId "{{D9657552-295D-476A-BBCD-204EEDA8611E}"
#define MyAppExeName "riftvault-desktop.exe"
#define MyAppCliName "riftvault.exe"
#define MyAppPublisher "RiftVault contributors"
#ifndef StagingDir
  #define StagingDir "..\dist\stage"
#endif

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppCopyright=Copyright (C) 2026 {#MyAppPublisher}
VersionInfoVersion={#MyAppVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} setup
DefaultDirName={localappdata}\Programs\RiftVault
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=RiftVault-Setup-{#MyAppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\branding\riftvault-icon.ico
LicenseFile=..\LICENSE
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes
CloseApplicationsFilter={#MyAppExeName},{#MyAppCliName}
RestartApplications=no
UsePreviousAppDir=yes
CreateUninstallRegKey=yes
ChangesAssociations=no

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Files]
Source: "{#StagingDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StagingDir}\{#MyAppCliName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Companion local de League of Legends"
Name: "{autoprograms}\{#MyAppName}\Desinstalar {#MyAppName}"; Filename: "{uninstallexe}"; Comment: "Remover o RiftVault"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Companion local de League of Legends"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Executar o RiftVault agora"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

