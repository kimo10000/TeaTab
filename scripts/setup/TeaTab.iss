[Setup]
AppId=TeaTab.Browser
AppName=TeaTab
AppVersion={#TeaTabVersion}
AppPublisher=TeaTab
AppPublisherURL=https://github.com/kimo10000/TeaTab
AppUpdatesURL=https://github.com/kimo10000/TeaTab/releases/latest
AppSupportURL=https://github.com/kimo10000/TeaTab/issues
VersionInfoVersion={#TeaTabNumericVersion}
VersionInfoProductVersion={#TeaTabNumericVersion}
VersionInfoDescription=TeaTab Setup
UninstallDisplayName=TeaTab {#TeaTabVersion}
UsePreviousTasks=yes
DisableReadyPage=yes
DefaultDirName={localappdata}\Programs\TeaTab
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableWelcomePage=no
WizardStyle=modern
SetupIconFile=..\..\assets\teatab.ico
OutputDir=..\..\target\setup
OutputBaseFilename=TeaTab-Setup
Compression=lzma2
SolidCompression=no
UninstallDisplayIcon={app}\TeaTab.exe
CloseApplications=yes
RestartApplications=no

[Messages]
WelcomeLabel2=This will install TeaTab for your Windows account.%n%nIf the Microsoft Edge WebView2 runtime is missing, setup will download and install it automatically. An internet connection is needed in that case.

[Tasks]
Name: desktopicon; Description: "Create a &desktop shortcut if missing"

[Files]
Source: "..\..\assets\adblock-notice.txt"; DestDir: "{app}\Notices"; Flags: ignoreversion
Source: "..\..\target\release\TeaTab.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\setup\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy

[Icons]
Name: "{userprograms}\TeaTab"; Filename: "{app}\TeaTab.exe"
Name: "{userdesktop}\TeaTab"; Filename: "{app}\TeaTab.exe"; Tasks: desktopicon; Check: not FileExists(ExpandConstant('{userdesktop}\TeaTab.lnk'))

[Run]
Filename: "{app}\TeaTab.exe"; Description: "Open TeaTab"; Flags: nowait postinstall skipifsilent

[Code]
function RuntimeAvailable: Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{tmp}\TeaTab.exe'), '--check-runtime', ExpandConstant('{tmp}'),
                 SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  if not FileExists(ExpandConstant('{tmp}\TeaTab.exe')) then
    ExtractTemporaryFile('TeaTab.exe');
  if RuntimeAvailable then begin
    Log('TeaTab detected WebView2.');
    exit;
  end;
  if not FileExists(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe')) then
    ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install',
              ExpandConstant('{tmp}'), SW_SHOW, ewWaitUntilTerminated, Code) or
     not RuntimeAvailable then
    Result := 'Microsoft Edge WebView2 could not be installed. Check your internet connection and retry setup.';
end;
