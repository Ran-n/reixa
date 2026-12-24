; ------------------------------------------------------------------------------
;+ Authors: 	Ran# <ran.hash@proton.me>
;+ Created: 	2026/12/02 09:11:29.644537
;+ Revised: 	2026/12/24 19:21:13.438634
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
; this name, a colon and the install folder (folder_mutex_name there).
#define RunningMutex "reixa-running"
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
; Setup asks a running copy to quit (PrepareToInstall in [Code]); one that doesn't is closed by force
; (Restart Manager). RestartApplications=no: Setup never starts the app except
; the [Run] entry below and, for an update, the reopening in [Code].
CloseApplications=force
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
; The setup an all-users update ran, copied here by the administrator's run
; (crates/model/update/src/install/helper/launching.rs); Windows removes it only at its next restart.
Type: files; Name: "{app}\reixa-update-setup-*.exe"

; Uninstalling removes only what was installed, and this copy's start-at-logon entry (see [Code]). Settings and logs stay in the user's data folder,
; %APPDATA%\Breren\reixa, which the uninstaller never touches.

[CustomMessages]
english.StillRunning=Reixa is running. Quit it from its tray icon (Quit), then click OK to go on, or Cancel to stop.
galician.StillRunning=Reixa está en marcha. Péchao desde a súa icona da bandexa (Saír) e preme Aceptar para seguir, ou Cancelar para parar.

[Code]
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
// waits for the closing copy to end, /PENDING=<note> names the note to delete when Setup finishes, and
// /REOPEN=window|tray says how the app comes back, and /DIR is the folder the installed copy is in.
// A reinstall passes none of them.
function SwitchValue(const Name: String): String;
begin
  Result := ExpandConstant('{param:' + Name + '|}');
end;

// A running copy is asked to quit, but a copy closing to update is waited for:
// it ends on its own and keeps its last settings. Past the wait, Setup stops before changing anything.
// In a plain install over a running copy, that copy is asked to quit: closing its window would only hide it.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Seconds, Waited, Code: Integer;
  Name: String;
begin
  Result := '';
  Name := RunningName(ExpandConstant('{app}'));
  Seconds := StrToIntDef(SwitchValue('WAITQUIT'), 0);
  Waited := 0;
  while (Waited < Seconds * 4) and CheckForMutexes(Name) do
  begin
    Sleep(250);
    Waited := Waited + 1;
  end;
  if (Seconds = 0) and CheckForMutexes(Name)
    and Exec(ExpandConstant('{app}\reixa.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) then
  begin
    // A copy that still runs after this is closed by CloseApplications.
    while (Waited < 45 * 4) and CheckForMutexes(Name) do
    begin
      Sleep(250);
      Waited := Waited + 1;
    end;
  end;
  if (Seconds > 0) and CheckForMutexes(Name) then
    Result := 'The running copy did not close within ' + IntToStr(Seconds) + ' seconds.';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Note: String;
begin
  if CurStep = ssPostInstall then
  begin
    MatchShortcutName(ExpandConstant('{autoprograms}'));
    MatchShortcutName(ExpandConstant('{autodesktop}'));
  end
  else if CurStep = ssDone then
  begin
    // The note goes only when the install finished: a failed or stopped update leaves it for the app.
    Note := SwitchValue('PENDING');
    if (Note <> '') and FileExists(Note) and not DeleteFile(Note) then
      Log('The update''s note could not be deleted: ' + Note);
  end;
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
    if not Exec(ExpandConstant('{win}\explorer.exe'), '"' + ProgramPath + '"', '', SW_SHOWNORMAL, ewNoWait, Code) then
      Log('The app could not be reopened: ' + SysErrorMessage(Code));
  end
  else if not Exec(ProgramPath, Arguments, '', SW_SHOWNORMAL, ewNoWait, Code) then
    Log('The app could not be reopened: ' + SysErrorMessage(Code));
end;

// Uninstall can't remove a running program, and Restart Manager only helps Setup: ask the user to quit
// first. A silent uninstall stops (exit code 1) rather than leave half the files behind.
function InitializeUninstall(): Boolean;
var
  Name: String;
begin
  Result := True;
  Name := RunningName(ExpandConstant('{app}'));
  while CheckForMutexes(Name) do
  begin
    if SuppressibleMsgBox(CustomMessage('StillRunning'), mbError, MB_OKCANCEL, IDCANCEL) = IDCANCEL then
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
