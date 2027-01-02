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
VersionInfoOriginalFileName=TeaTab-Setup.exe
VersionInfoProductTextVersion={#TeaTabVersion}
#ifdef TeaTabSigned
SignTool=TeaTab
SignedUninstaller=yes
#endif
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

#ifndef TeaTabSigned
[InstallDelete]
Type: files; Name: "{app}\TeaTab.signed"
#endif

[UninstallDelete]
Type: files; Name: "{app}\TeaTab.Update\TeaTab-Setup.exe"
Type: files; Name: "{app}\TeaTab.Update\pending.txt"
Type: files; Name: "{app}\TeaTab.Update\owner.lock"
Type: dirifempty; Name: "{app}\TeaTab.Update"

[Files]
#ifdef TeaTabSigned
Source: "..\..\target\setup\TeaTab.signed"; DestDir: "{app}"; Flags: ignoreversion
#endif
Source: "..\..\assets\adblock-notice.txt"; DestDir: "{app}\Notices"; Flags: ignoreversion
Source: "..\..\target\setup\TeaTab.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\setup\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy

[Icons]
Name: "{userprograms}\TeaTab"; Filename: "{app}\TeaTab.exe"
Name: "{userdesktop}\TeaTab"; Filename: "{app}\TeaTab.exe"; Tasks: desktopicon; Check: not FileExists(ExpandConstant('{userdesktop}\TeaTab.lnk'))

[Run]
Filename: "{app}\TeaTab.exe"; Description: "Open TeaTab"; Flags: nowait postinstall skipifsilent

[Code]
var
  PreviousBrowser: String;
  ReplacementVerified: Boolean;
  ProbeFailed: Boolean;
  SetupCompleted: Boolean;

function Updating: Boolean;
begin
  Result := ExpandConstant('{param:TeaTabUpdate|0}') = '1';
end;

procedure RestorePrevious;
var
  Target: String;
begin
  if PreviousBrowser = '' then exit;
  Target := ExpandConstant('{app}\TeaTab.exe');
  if FileCopy(PreviousBrowser, Target, False) and
      (GetSHA256OfFile(PreviousBrowser) = GetSHA256OfFile(Target)) then begin
    Log('Restored the previous browser.');
    PreviousBrowser := '';
  end else
    Log('Could not restore the previous browser. Run a verified setup again.');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if PreviousBrowser = '' then exit;
  if CurStep = ssPostInstall then begin
    Log('Checking the installed replacement.');
    if not Exec(ExpandConstant('{app}\TeaTab.exe'), '--check-runtime', ExpandConstant('{app}'),
                SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then begin
      ProbeFailed := True;
      RestorePrevious;
    end else
      ReplacementVerified := True;
  end;
  if CurStep = ssDone then SetupCompleted := ReplacementVerified;
end;

function GetCustomSetupExitCode: Integer;
begin
  if ProbeFailed then Result := 12 else Result := 0;
end;

procedure DeinitializeSetup;
begin
  { A later setup failure also requires the old browser. }
  if not SetupCompleted then RestorePrevious;
end;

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
  if Updating then begin
    Result := 'Close every TeaTab window and check for updates again.';
    for Code := 1 to 40 do begin
      if not CheckForMutexes('Local\TeaTab.Browser.Running') then break;
      Sleep(250);
    end;
    if CheckForMutexes('Local\TeaTab.Browser.Running') then exit;
    Log('Preparing a signed upgrade.');
    Result := 'The installed application could not be backed up.';
    if not FileExists(ExpandConstant('{app}\TeaTab.signed')) then exit;
    if not FileCopy(ExpandConstant('{app}\TeaTab.exe'), ExpandConstant('{tmp}\previous.exe'), False) then exit;
    PreviousBrowser := ExpandConstant('{tmp}\previous.exe');
    Result := '';
  end;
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
