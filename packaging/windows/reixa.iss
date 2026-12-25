; ------------------------------------------------------------------------------
;+ Authors: 	Ran# <ran.hash@proton.me>
;+ Created: 	2026/12/02 09:11:29.644537
;+ Revised: 	2026/12/25 16:57:41.971339
; ------------------------------------------------------------------------------

; Reixa installer: for all users, into Program Files with administrator rights. The dialog, or /CURRENTUSER,
; installs for this user alone instead, into %LOCALAPPDATA%\Programs\Reixa. An update keeps the mode the copy has.
; Built by build-installer.ps1, which passes /DAppVersion, /DNumericVersion, /DSourceExe,
; /DOutputDir and /DOutputName (the asset name from reixa-asset-name, the one place it is made).

#ifndef AppVersion
  #error AppVersion must be passed: /DAppVersion=X.Y.Z
#endif
#ifndef SourceExe
  #error SourceExe must be passed: /DSourceExe=path\to\reixa.exe
#endif
#ifndef OutputDir
  #error OutputDir must be passed: /DOutputDir=folder
#endif
#ifndef OutputName
  #error OutputName must be passed: /DOutputName=<asset name without .exe>
#endif
; Windows' file version takes only numbers: X.Y.Z without a pre-release suffix.
#ifndef NumericVersion
  #define NumericVersion AppVersion
#endif
; Must equal RUNNING_MUTEX in crates/platform/desktop/src/running_mark.rs; the mutex checked is
; this name, a colon and the install folder (folder_mutex_name there), in this session and for the whole computer (Global\).
#define RunningMutex "reixa-running"
; Must equal ADMIN_PID in crates/model/update/src/install/setup.rs.
#define StartedFile "reixa-setup.pid"
#define AppDisplayName "Reixa"
; Must equal KEY in crates/platform/windows/src/autostart.rs, and the entry's name the one Places::entry gives it.
#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
; Never change: a newer installer upgrades in place, and the app updates this record
; (crates/model/update/src/registration.rs checks the two agree). Inno reads "{{" as one "{".
AppId={{490E8F42-4682-4B55-B266-2E4638F308CD}
AppName={#AppDisplayName}
AppVersion={#AppVersion}
; The plain name: "Reixa version X" would go stale after an in-app update.
AppVerName={#AppDisplayName}
AppPublisher=Breren
AppPublisherURL=https://github.com/Ran-n/reixa
AppSupportURL=https://github.com/Ran-n/reixa/issues
AppUpdatesURL=https://github.com/Ran-n/reixa/releases
; {autopf} is %LOCALAPPDATA%\Programs for a per-user install and Program Files for an all-users one.
DefaultDirName={autopf}\{#AppDisplayName}
DisableProgramGroupPage=yes
DisableDirPage=auto
; For all users, and the dialog says so first. "dialog" has to stay: without it Setup ignores
; UsePreviousPrivileges, which keeps an existing install in its own mode and folder. A per-user copy updating
; itself would then become a second, all-users one.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
UsePreviousPrivileges=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
SetupIconFile=..\..\assets\logo.ico
UninstallDisplayIcon={app}\reixa.exe
UninstallDisplayName={#AppDisplayName}
LicenseFile=..\..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Setup asks a running copy to quit, and stops if it doesn't (PrepareToInstall in [Code]). Inno's own way would close,
; by force in a silent run, every program that has reixa.exe open at that moment, such as an antivirus or a backup reading it.
; Nor does Setup start the app, except for the [Run] entry below and, for an update, the reopening in [Code].
CloseApplications=no
RestartApplications=no
VersionInfoVersion={#NumericVersion}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
; Not among the translations Inno Setup ships: its user-contributed one, kept here unchanged.
Name: "galician"; MessagesFile: "languages\Galician.isl"

[Tasks]
; off by default: the desktop shortcut is opt-in
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; The same binary as the portable release, under the plain name.
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "reixa.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppDisplayName}"; Filename: "{app}\reixa.exe"
Name: "{autodesktop}\{#AppDisplayName}"; Filename: "{app}\reixa.exe"; Tasks: desktopicon

[Run]
; A normal install offers to open the app at the end; a silent one never does. runasoriginaluser:
; an all-users install runs with administrator rights, and the app must not inherit them.
Filename: "{app}\reixa.exe"; Description: "{cm:LaunchProgram,Reixa}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallDelete]
; What an in-app update set aside, or left from an interrupted one (crates/platform/desktop/src/swap.rs
; and replace.rs): the old program until the next restart, a staged copy, and the write probe.
Type: files; Name: "{app}\reixa.exe.old"
Type: files; Name: "{app}\reixa.exe.new"
Type: files; Name: "{app}\reixa.exe.probe"
Type: files; Name: "{app}\reixa.exe.checked"
; What an all-users update leaves here (crates/model/update/src/install): the setup it ran, which Windows removes only at its
; next restart, its log, its process id, its temporary files, and why an administrator's run refused.
Type: files; Name: "{app}\reixa-update-setup*"
Type: files; Name: "{app}\{#StartedFile}"
Type: files; Name: "{app}\reixa-update.reason"
Type: filesandordirs; Name: "{app}\reixa-update-temp"

; Uninstalling removes only what was installed, and this copy's start-at-logon entry (see [Code]). Settings and logs stay in the user's data folder,
; %APPDATA%\Breren\reixa, which the uninstaller never touches.

[CustomMessages]
english.StillRunning=Reixa is running. Quit it from its tray icon (Quit), then click OK to go on, or Cancel to stop.
galician.StillRunning=Reixa está en marcha. Péchao desde a súa icona da bandexa (Saír) e preme Aceptar para seguir, ou Cancelar para parar.
english.NotClosed=Reixa is still running, so nothing was changed. Quit it from its tray icon (Quit), then try again.
galician.NotClosed=Reixa segue en marcha, así que non se cambiou nada. Péchao desde a súa icona da bandexa (Saír) e téntao de novo.
english.Elsewhere=Reixa is open in another person's session on this computer. Quit it there, then try again.
galician.Elsewhere=Reixa está en marcha na sesión doutra persoa neste ordenador. Péchao alí e téntao de novo.

[Code]
const
  // WTS_INFO_CLASS, and the session this program is in.
  WTSUserName = 5;
  WTSDomainName = 7;
  WTSCurrentSession = $FFFFFFFF;

// Setup is a 32-bit program, so a pointer fits in a Cardinal.
function WTSQuerySessionInformation(Server, Session: Cardinal; What: Integer; var Text, Bytes: Cardinal): Boolean;
  external 'WTSQuerySessionInformationW@wtsapi32.dll stdcall setuponly';
procedure WTSFreeMemory(Text: Cardinal);
  external 'WTSFreeMemory@wtsapi32.dll stdcall setuponly';
function CopyText(Into: String; Text: Cardinal; Room: Integer): Cardinal;
  external 'lstrcpynW@kernel32.dll stdcall setuponly';
function SetEnvironmentVariable(Name, Value: String): Boolean;
  external 'SetEnvironmentVariableW@kernel32.dll stdcall setuponly';

// The running mark of a copy in this folder, as the app names it (folder_mutex_name in
// crates/platform/desktop/src/running_mark.rs): a copy running anywhere else doesn't count.
function RunningName(const Folder: String): String;
var
  Path: String;
begin
  Path := Lowercase(Folder);
  StringChangeEx(Path, '\', '/', True);
  // CheckForMutexes takes a comma-separated list.
  StringChangeEx(Path, ',', ';', True);
  while (Length(Path) > 0) and (Path[Length(Path)] = '/') do
    Delete(Path, Length(Path), 1);
  Result := '{#RunningMutex}:' + Path;
end;

// The same in any session: a copy for all users may be open in another person's.
function RunningAnywhere(const Folder: String): Boolean;
begin
  Result := CheckForMutexes(RunningName(Folder) + ',Global\' + RunningName(Folder));
end;

// Whether the only copies open are in other sessions, where neither Setup nor --quit can close them.
function OnlyElsewhere(const Folder: String): Boolean;
begin
  Result := RunningAnywhere(Folder) and not CheckForMutexes(RunningName(Folder));
end;

// What Windows says of the person whose session this is; empty when it can't say.
function OfSession(const What: Integer): String;
var
  Text, Bytes: Cardinal;
begin
  Result := '';
  if not WTSQuerySessionInformation(0, WTSCurrentSession, What, Text, Bytes) then
    Exit;
  // Room for the longest name, and the zero after it.
  SetLength(Result, 1024);
  CopyText(Result, Text, 1024);
  Result := Copy(Result, 1, Pos(#0, Result) - 1);
  WTSFreeMemory(Text);
end;

// Whether Setup runs as the person whose session this is. It doesn't when the administrator prompt was answered with
// another account's password. Unknown counts as no, and is logged: the app then stays closed rather than open as somebody else's.
function IsSessionUser(): Boolean;
var
  Name, Domain: String;
begin
  Name := OfSession(WTSUserName);
  Domain := OfSession(WTSDomainName);
  Result := (Name <> '') and (CompareText(Name, GetUserNameString) = 0)
    and (CompareText(Domain, GetEnv('USERDOMAIN')) = 0);
  if Name = '' then
    Log('Whose session this is could not be told.');
end;

// Whether the app's shortcut in Folder (the Start menu's or the desktop's) is spelled as the
// current name. Windows keeps the spelling of a file written over, so Setup renames it.
procedure MatchShortcutName(const Folder: String);
var
  Found: TFindRec;
  OldName: String;
begin
  if not FindFirst(AddBackslash(Folder) + '{#AppDisplayName}.lnk', Found) then
    Exit;
  OldName := Found.Name;
  FindClose(Found);
  // Pascal Script compares strings with case.
  if (OldName <> '{#AppDisplayName}.lnk') and
    not RenameFile(AddBackslash(Folder) + OldName, AddBackslash(Folder) + '{#AppDisplayName}.lnk') then
    Log('A shortcut''s name could not be corrected: ' + OldName);
end;

// The app's own update runs Setup with these (crates/model/update/src/install/setup.rs): /WAITQUIT=<seconds>
// waits for the closing copy to end, /PENDING=<note> names the note to delete when Setup finishes (see DeleteNote), and
// /REOPEN=window|tray says how the app comes back, and /DIR is the folder the installed copy is in.
// A reinstall passes none of them.
function SwitchValue(const Name: String): String;
begin
  Result := ExpandConstant('{param:' + Name + '|}');
end;

// Whether the program's file can be replaced: Windows lets nobody write to that of a running program, which can last a
// moment longer than the program's running mark.
function IsProgramFree(const Path: String): Boolean;
var
  Stream: TFileStream;
begin
  Result := True;
  if not FileExists(Path) then
    Exit;
  try
    Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareDenyNone);
    Stream.Free;
  except
    Result := False;
  end;
end;

// Asks this person's running copy to quit, and says whether there was one: the program's exit code is 0 only then.
function AskToQuit(const ProgramPath: String): Boolean;
var
  Code: Integer;
begin
  Result := ExecAsOriginalUser(ProgramPath, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

// A running copy is asked to quit, but a copy closing to update is waited for:
// it ends on its own and keeps its last settings. Past the wait, Setup stops before changing anything.
// In a plain install over a running copy, that copy is asked to quit: closing its window would only hide it. The person who
// started Setup asks, not the administrator whose password the prompt may have been given: Windows lets another account
// neither ask nor, perhaps, see the running mark, so for such an administrator a program file in use counts as well.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Seconds, Waited, Asked: Integer;
  Folder, Name, ProgramPath: String;
begin
  Result := '';
  Folder := ExpandConstant('{app}');
  Name := RunningName(Folder);
  ProgramPath := ExpandConstant('{app}\reixa.exe');
  Seconds := StrToIntDef(SwitchValue('WAITQUIT'), 0);
  Waited := 0;
  while (Waited < Seconds * 4) and RunningAnywhere(Folder) do
  begin
    Sleep(250);
    Waited := Waited + 1;
  end;
  Asked := 0;
  if (Seconds = 0) and (CheckForMutexes(Name) or (not IsSessionUser() and not IsProgramFree(ProgramPath))) then
  begin
    // Asked again each second, which also tells when it has ended.
    while (Asked < 45) and AskToQuit(ProgramPath) do
    begin
      Sleep(1000);
      Asked := Asked + 1;
    end;
    // The mark can last a moment longer than the answer.
    Waited := 0;
    while (Waited < 5 * 4) and CheckForMutexes(Name) do
    begin
      Sleep(250);
      Waited := Waited + 1;
    end;
  end;
  if Asked >= 45 then
    Result := CustomMessage('NotClosed')
  else if OnlyElsewhere(Folder) then
    Result := CustomMessage('Elsewhere')
  else if (Seconds > 0) and CheckForMutexes(Name) then
    Result := 'The running copy did not close within ' + IntToStr(Seconds) + ' seconds.'
  else if CheckForMutexes(Name) then
    Result := CustomMessage('NotClosed');
  if Result <> '' then
    Exit;
  // Past this Setup tries all the same: another program may be reading the file, and most let it be replaced.
  Waited := 0;
  while (Waited < 10 * 4) and not IsProgramFree(ProgramPath) do
  begin
    Sleep(250);
    Waited := Waited + 1;
  end;
end;

// Deletes what says that this setup is under way. With administrator rights that is only its own file in the program's
// folder: a path given to it may lead through a folder of the user's, which any program of theirs can point elsewhere.
// Versions up to 0.4.0 give such a path; the app removes that note itself when it next starts.
procedure DeleteNote();
var
  Note: String;
begin
  Note := SwitchValue('PENDING');
  if Note = '' then
    Exit;
  if IsAdminInstallMode then
  begin
    if CompareText(Note, ExpandConstant('{app}\{#StartedFile}')) <> 0 then
      Log('The update''s note is outside the program''s folder; it is left to the app: ' + Note);
    Note := ExpandConstant('{app}\{#StartedFile}');
  end;
  if FileExists(Note) and not DeleteFile(Note) then
    Log('The update''s note could not be deleted: ' + Note);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    MatchShortcutName(ExpandConstant('{autoprograms}'));
    MatchShortcutName(ExpandConstant('{autodesktop}'));
  end
  else if CurStep = ssDone then
    // The note goes only when the install finished: a failed or stopped update leaves it for the app.
    DeleteNote();
end;

// After the app's own update, finished or not, the app comes back on its own, in the tray when it was there.
// Nothing reopens after a plain install or reinstall. A copy still running (Setup stopped before it closed)
// is left alone: starting it again would bring its window up.
procedure DeinitializeSetup();
var
  Folder, ProgramPath, Arguments: String;
  Code: Integer;
begin
  if SwitchValue('PENDING') = '' then
    Exit;
  Folder := SwitchValue('DIR');
  if Folder = '' then
  begin
    Log('The app could not be reopened: no install folder was given.');
    Exit;
  end;
  if CheckForMutexes(RunningName(Folder)) then
  begin
    Log('The app is still running, so it is not reopened.');
    Exit;
  end;
  if IsAdminInstallMode and not IsSessionUser() then
  begin
    Log('Setup may run as another account than the session''s, so the app is not reopened: it would open as theirs.');
    Exit;
  end;
  ProgramPath := AddBackslash(Folder) + 'reixa.exe';
  if not FileExists(ProgramPath) then
  begin
    Log('The app could not be reopened: ' + ProgramPath + ' is missing.');
    Exit;
  end;
  Arguments := '';
  if SwitchValue('REOPEN') = 'tray' then
    Arguments := '--minimized';
  // An all-users setup runs elevated, and its app comes back with its window: the app is started through Explorer, which starts it with the
  // user's own rights. Explorer doesn't pass on this setup's environment, so a per-user setup starts
  // the app directly, as the environment it was given (the installer test's scratch settings) needs.
  if IsAdminInstallMode then
  begin
    // The administrator's run gave this setup a temporary folder in the program's, which the app must not get.
    SetEnvironmentVariable('TMP', ExpandConstant('{localappdata}\Temp'));
    SetEnvironmentVariable('TEMP', ExpandConstant('{localappdata}\Temp'));
    if not Exec(ExpandConstant('{win}\explorer.exe'), '"' + ProgramPath + '"', '', SW_SHOWNORMAL, ewNoWait, Code) then
      Log('The app could not be reopened: ' + SysErrorMessage(Code));
  end
  else if not Exec(ProgramPath, Arguments, '', SW_SHOWNORMAL, ewNoWait, Code) then
    Log('The app could not be reopened: ' + SysErrorMessage(Code));
end;

// Uninstall can't remove a running program: ask the user to quit
// first. A silent uninstall stops (exit code 1) rather than leave half the files behind.
function InitializeUninstall(): Boolean;
var
  Folder, Told: String;
begin
  Result := True;
  Folder := ExpandConstant('{app}');
  while RunningAnywhere(Folder) do
  begin
    Told := CustomMessage('StillRunning');
    if OnlyElsewhere(Folder) then
      Told := CustomMessage('Elsewhere');
    if SuppressibleMsgBox(Told, mbError, MB_OKCANCEL, IDCANCEL) = IDCANCEL then
    begin
      Result := False;
      Exit;
    end;
  end;
end;

// The app's start-at-logon entry shares its name with a portable copy's: it is removed only when it starts
// this installed program.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  if RegQueryStringValue(HKEY_CURRENT_USER, '{#RunKey}', '{#AppDisplayName}', Command)
    and (Pos(Lowercase(ExpandConstant('{app}\reixa.exe')), Lowercase(Command)) > 0)
    and not RegDeleteValue(HKEY_CURRENT_USER, '{#RunKey}', '{#AppDisplayName}') then
    Log('The start-at-logon entry could not be removed.');
end;
