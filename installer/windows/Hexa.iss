#define AppVersion "0.4.0"
#ifndef AppName
#define AppName "Hexa"
#endif
#ifndef AppIdentity
#define AppIdentity "Qimi.PersonalVault"
#endif
#ifndef LegacyName
#define LegacyName "栖密 Qimi"
#endif
#ifndef OutputName
#define OutputName "Hexa-Setup-" + AppVersion + "-x64"
#endif

[Setup]
AppId={#AppIdentity}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Hexa
AppComments=Fully offline personal password vault
DefaultDirName={localappdata}\Programs\Hexa
DefaultGroupName={#AppName}
AllowNoIcons=no
DisableProgramGroupPage=yes
DisableDirPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
SetupIconFile=..\..\apps\windows\resources\hexa.ico
UninstallDisplayIcon={app}\Hexa.exe
UninstallDisplayName={#AppName}
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription=Hexa installer
OutputDir=..\..\dist\installer
OutputBaseFilename={#OutputName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupLogging=no
CloseApplications=no
RestartApplications=no
Uninstallable=yes
UsePreviousAppDir=yes
UsePreviousGroup=no
UsePreviousTasks=yes
AllowUNCPath=no
AllowNetworkDrive=no
ChangesAssociations=no
DisableWelcomePage=no

[Languages]
Name: "chinesesimp"; MessagesFile: "Languages\ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[CustomMessages]
chinesesimp.DesktopShortcut=创建桌面快捷方式
chinesesimp.ShortcutDescription=Hexa（赫克萨）· 完全离线密码本
chinesesimp.RunQimi=立即打开 Hexa
english.DesktopShortcut=Create a desktop shortcut
english.ShortcutDescription=Hexa - Offline password vault
english.RunQimi=Open Hexa
japanese.DesktopShortcut=デスクトップにショートカットを作成
japanese.ShortcutDescription=Hexa - オフラインのパスワード保管庫
japanese.RunQimi=Hexa を開く

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopShortcut}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\dist\windows\Hexa.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\apps\windows\resources\hexa.ico"; DestDir: "{app}"; DestName: "Hexa.ico"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.zh-CN.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.ja.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\gpui-licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\Hexa.exe"; WorkingDir: "{app}"; IconFilename: "{app}\Hexa.exe"; Comment: "{cm:ShortcutDescription}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\Hexa.exe"; WorkingDir: "{app}"; IconFilename: "{app}\Hexa.exe"; Comment: "{cm:ShortcutDescription}"; Tasks: desktopicon

[InstallDelete]
; Exact legacy application files/links only. Never recurse into data directories.
Type: files; Name: "{app}\Qimi.exe"
Type: files; Name: "{app}\qimi.ico"
Type: files; Name: "{userdesktop}\{#LegacyName}.lnk"
Type: files; Name: "{userprograms}\{#LegacyName}\{#LegacyName}.lnk"
Type: dirifempty; Name: "{userprograms}\{#LegacyName}"

#if AppName == "Hexa"
Type: files; Name: "{userdesktop}\Hexa（赫克萨）.lnk"
Type: files; Name: "{userprograms}\Hexa（赫克萨）\Hexa（赫克萨）.lnk"
Type: dirifempty; Name: "{userprograms}\Hexa（赫克萨）"
#endif

[Run]
Filename: "{app}\Hexa.exe"; Description: "{cm:RunQimi}"; Flags: nowait postinstall skipifsilent unchecked

; Intentionally no [UninstallDelete] or user-data registry entries.
; Uninstall removes tracked application files/shortcuts only, never the vault.
