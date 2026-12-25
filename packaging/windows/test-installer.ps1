<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/02 09:12:32.150000
+ Revised: 	2026/12/25 03:53:37.735958
#>

# Tests the Windows setup silently: refuses to run while Reixa is installed on this account, then installs,
# reinstalls over itself and over a running copy, runs the update route the app uses (wait for the closing copy,
# renew the shortcut spelling, delete the note, reopen the app; and give up on a copy that doesn't close), refuses
# to replace a copy that doesn't quit, leaves another program that reads Reixa's file running, refuses to uninstall a running
# copy, and uninstalls, checking that nothing is left. That copy is this user's alone; only its
# first install says so, so the later runs also show that Setup keeps the mode. With administrator rights it then installs
# as a new user would, for all users: that setup stops while a copy is open in another session (a mark for the whole computer
# stands for it), leaves the note an older version put in the user's folder, and uninstalls with all an update left.
#
#   powershell -File packaging\windows\test-installer.ps1 [-Installer <setup.exe>]
#
# -Installer defaults to dist\<the setup's asset name>. Everything happens in a scratch folder under target\, with
# the desktop shortcut on. Every copy the test starts reads a scratch settings folder (REIXA_DATA), never
# your own. A failure keeps Setup's logs in target\installer-test-logs. Exit code 0 means every step passed.
param(
    [string]$Installer
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
. (Join-Path $root 'scripts\release-common.ps1')
Set-Location $root

$AppId = '{490E8F42-4682-4B55-B266-2E4638F308CD}'
$DisplayName = 'Reixa'
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${AppId}_is1"
$AllUsersKey = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${AppId}_is1"
$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$buildRoot = Join-Path $root 'target'
$scratch = Join-Path $buildRoot 'installer-test'
$installDir = Join-Path $scratch 'reixa'
$exePath = Join-Path $installDir 'reixa.exe'
$uninstaller = Join-Path $installDir 'unins000.exe'
$configDir = Join-Path $scratch 'config'
$silent = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')

Add-Type -Namespace Win32 -Name Mutex -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern System.IntPtr OpenMutexW(uint access, bool inherit, string name);
[DllImport("kernel32.dll")]
public static extern bool CloseHandle(System.IntPtr handle);
'@

function Assert-That([bool]$condition, [string]$message) {
    if (-not $condition) { throw "installer test failed: $message" }
}

function Get-Shortcuts {
    @{
        StartMenu = Join-Path ([Environment]::GetFolderPath('Programs')) "$DisplayName.lnk"
        Desktop   = Join-Path ([Environment]::GetFolderPath('Desktop')) "$DisplayName.lnk"
    }
}

function Get-ShortcutTarget([string]$path) {
    (New-Object -ComObject WScript.Shell).CreateShortcut($path).TargetPath
}

function Remove-Scratch {
    $full = [IO.Path]::GetFullPath($scratch)
    $inside = [IO.Path]::GetFullPath($buildRoot).TrimEnd('\') + '\'
    if (-not $full.StartsWith($inside, [StringComparison]::OrdinalIgnoreCase)) {
        throw "refusing to delete ${full}: it is outside ${inside}"
    }
    # A copy just stopped can hold its program for a moment after it ends.
    foreach ($try in 1..10) {
        if (-not (Test-Path $full)) { return }
        try { Remove-Item -Recurse -Force -Confirm:$false $full -ErrorAction Stop; return }
        catch { if ($try -eq 10) { throw } else { Start-Sleep -Milliseconds 500 } }
    }
}

function Invoke-Setup([string[]]$arguments, [string]$setup) {
    $process = Start-Process -FilePath $setup -ArgumentList $arguments -Wait -PassThru
    Assert-That ($process.ExitCode -eq 0) "setup exited with $($process.ExitCode)"
}

function Invoke-Uninstall {
    (Start-Process -FilePath $uninstaller -ArgumentList $silent -Wait -PassThru).ExitCode
}

# The running mark's name of a copy in $folder.
function Get-MarkName([string]$folder) {
    # A-Z only, as Inno Setup's Lowercase and the app's to_ascii_lowercase do.
    $lower = [regex]::Replace($folder, '[A-Z]', { param($m) $m.Value.ToLowerInvariant() })
    'reixa-running:' + $lower.Replace('\', '/').Replace(',', ';').TrimEnd('/')
}

# Whether the running mark of a copy in the scratch folder exists: the mutex the uninstaller and Setup check
# (folder_mutex_name in crates/platform/desktop/src/running_mark.rs). A copy running elsewhere has another name.
function Test-RunningMark {
    # SYNCHRONIZE access is enough to see that it exists.
    $handle = [Win32.Mutex]::OpenMutexW(0x00100000, $false, (Get-MarkName $installDir))
    if ($handle -eq [IntPtr]::Zero) { return $false }
    [Win32.Mutex]::CloseHandle($handle) | Out-Null
    $true
}

function Get-ScratchCopies {
    @(Get-CimInstance Win32_Process -Filter "Name = 'reixa.exe'" | Where-Object { $_.ExecutablePath -ieq $exePath })
}

# Starts the installed program on the scratch settings, with its window, and waits until it marks itself running.
function Start-Installed {
    $process = Start-Process -FilePath $exePath -PassThru
    $deadline = (Get-Date).AddSeconds(20)
    while (-not (Test-RunningMark) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
    Assert-That (Test-RunningMark) 'the installed program never marked itself running'
    $process
}

# Stops a copy the test started, and waits for it; a refused kill is retried by id.
function Stop-Installed($process) {
    if ($process -and -not $process.HasExited) {
        try { $process.Kill() }
        catch {
            Write-Output "the test copy $($process.Id) refused the kill ($($_.Exception.Message)); stopping it by id"
            Stop-Process -Id $process.Id -Force
        }
        Assert-That ($process.WaitForExit(10000)) "the test copy $($process.Id) didn't stop"
    }
}

# Starts Setup the way the app's own update does (crates/model/update/src/install/setup.rs): silent, into the scratch
# folder, with the note the setup deletes when it finishes, and the wait for the closing copy.
function Start-Update([int]$wait) {
    $arguments = $silent + @("`"/DIR=$installDir`"", "`"/LOG=$updates\setup.log`"", "`"/PENDING=$note`"", "/WAITQUIT=$wait", '/REOPEN=tray')
    Start-Process -FilePath $Installer -ArgumentList $arguments -PassThru
}

# The copy Setup reopened: running from the install folder, exactly one.
function Wait-Reopened {
    $deadline = (Get-Date).AddSeconds(20)
    while (-not (Test-RunningMark) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
    Assert-That (Test-RunningMark) 'setup didn''t reopen the app'
    # @(): a single CIM object, unrolled from the function's output, has no Count in Windows PowerShell 5.1
    $copies = @(Get-ScratchCopies)
    Assert-That ($copies.Count -eq 1) "$($copies.Count) copies run from $installDir"
    Get-Process -Id $copies[0].ProcessId
}

function Test-Installed {
    Assert-That (Test-Path $exePath) "$exePath is missing"
    $record = Get-ItemProperty $UninstallKey
    Assert-That ($record.DisplayName -eq $DisplayName) "the record is named '$($record.DisplayName)'"
    Assert-That ($record.DisplayVersion -eq $version) "the record says $($record.DisplayVersion), the manifest $version"
    foreach ($shortcut in $shortcuts.Values) {
        Assert-That (Test-Path $shortcut) "$shortcut is missing"
        $target = Get-ShortcutTarget $shortcut
        Assert-That ($target -ieq $exePath) "$shortcut points at $target"
    }
    $printed = (& $exePath --version | Out-String).Trim()
    Assert-That ($printed -eq "$DisplayName $version") "--version printed '$printed', expected '$DisplayName $version'"
    $details = (Get-Item $exePath).VersionInfo
    Assert-That ($details.ProductVersion -eq $version) "the program's details say $($details.ProductVersion), the manifest $version"
    Assert-That ($details.CompanyName -eq 'Breren') "the program's company is '$($details.CompanyName)'"
    Assert-That ($details.FileDescription -eq $DisplayName) "Task Manager would show '$($details.FileDescription)'"
}

function Get-LogonEntry {
    (Get-ItemProperty $RunKey -ErrorAction SilentlyContinue).$DisplayName
}

function Remove-LogonEntry {
    if (Get-LogonEntry) { Remove-ItemProperty -Path $RunKey -Name $DisplayName -Confirm:$false }
}

# A silent install that chooses nothing is for all users: Program Files, the machine's record and Start menu.
function Test-AllUsers {
    $folder = Join-Path $env:ProgramFiles $DisplayName
    $shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) "$DisplayName.lnk"
    try {
        Invoke-Setup $silent $Installer
        Assert-That (Test-Path (Join-Path $folder 'reixa.exe')) "$folder has no program"
        Assert-That ((Get-ItemProperty $AllUsersKey).DisplayVersion -eq $version) 'the all-users record has another version'
        Assert-That (-not (Test-Path $UninstallKey)) 'an all-users install wrote this user''s record'
        Assert-That (Test-Path $shortcut) "$shortcut is missing"

        # Without /DIR, so that Setup doesn't open the app, which would use the real settings.
        Set-Content -Path $note -Value 'pending'
        Set-Content -Path (Join-Path $folder 'reixa-setup.pid') -Value '1'
        Invoke-Setup ($silent + "`"/PENDING=$note`"") $Installer
        Assert-That (Test-Path $note) 'an administrator''s setup deleted a file in the user''s folder'
        Assert-That (-not (Test-Path (Join-Path $folder 'reixa-setup.pid'))) 'setup left its process id'
        Remove-Item $note

        $elsewhere = New-Object Threading.Mutex($false, "Global\$(Get-MarkName $folder)")
        try {
            $setup = Start-Process -FilePath $Installer -ArgumentList $silent -Wait -PassThru
            Assert-That ($setup.ExitCode -ne 0) 'setup went on although a copy was open in another session'
            $remover = Start-Process -FilePath (Join-Path $folder 'unins000.exe') -ArgumentList $silent -Wait -PassThru
            Assert-That ($remover.ExitCode -ne 0) 'the uninstaller went on although a copy was open in another session'
        }
        finally { $elsewhere.Dispose() }

        foreach ($left in 'reixa-update-setup.log', 'reixa-setup.pid', 'reixa-update.reason', 'reixa.exe.checked') {
            Set-Content -Path (Join-Path $folder $left) -Value 'left by an all-users update'
        }
        New-Item -ItemType Directory (Join-Path $folder 'reixa-update-temp\is-LEFT.tmp') | Out-Null
    }
    finally {
        $remover = Join-Path $folder 'unins000.exe'
        if (Test-Path $remover) { Start-Process -FilePath $remover -ArgumentList $silent -Wait }
    }
    $deadline = (Get-Date).AddSeconds(20)
    while ((Test-Path $folder) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
    foreach ($left in $folder, $AllUsersKey, $shortcut) { Assert-That (-not (Test-Path $left)) "$left was left" }
}

# Uninstalls, and checks that nothing of the installation is left.
function Test-Uninstall {
    $code = Invoke-Uninstall
    Assert-That ($code -eq 0) "the uninstaller exited with $code"
    # The uninstaller finishes by deleting itself from a copy that runs on after it exits: wait for it.
    $deadline = (Get-Date).AddSeconds(20)
    while ((Test-Path $installDir) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
    Assert-That (-not (Test-Path $installDir)) "files were left in $installDir"
    Assert-That (-not (Test-Path $UninstallKey)) 'the installed-app record was left'
    foreach ($shortcut in $shortcuts.Values) { Assert-That (-not (Test-Path $shortcut)) "$shortcut was left" }
}

function Stop-ScratchCopies {
    foreach ($copy in Get-ScratchCopies) {
        try { Stop-Process -Id $copy.ProcessId -Force }
        catch { Write-Warning "a copy of the test ($($copy.ProcessId)) couldn't be stopped: $_" }
    }
}

# --- before anything is installed ---------------------------------------------------------------

$version = Get-AppVersion
if (-not $Installer) { $Installer = Join-Path $root "dist\$(Get-AssetName -Form setup)" }
Assert-That (Test-Path -LiteralPath $Installer -PathType Leaf) "no setup at $Installer; build it first (build-installer.ps1)"
$Installer = (Resolve-Path $Installer).Path
$shortcuts = Get-Shortcuts

# A real installation (its record, the all-users record, a shortcut, or its program in a usual folder) is never
# touched: the test refuses to run beside it. A record a stopped test left behind counts too.
$real = @()
foreach ($key in $UninstallKey, $AllUsersKey) { if (Test-Path $key) { $real += $key } }
$usualFolders = @(
    (Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\Reixa'),
    (Join-Path $env:ProgramFiles 'Reixa')
)
$possible = @($shortcuts.Values) + @(
    (Join-Path ([Environment]::GetFolderPath('CommonPrograms')) "$DisplayName.lnk"),
    (Join-Path ([Environment]::GetFolderPath('CommonDesktopDirectory')) "$DisplayName.lnk")
) + @($usualFolders | ForEach-Object { Join-Path $_ 'reixa.exe' })
foreach ($path in $possible) { if (Test-Path $path) { $real += $path } }
if (Get-LogonEntry) { $real += "the logon entry $(Get-LogonEntry)" }
Assert-That ($real.Count -eq 0) "Reixa is installed on this account ($($real -join ', ')): uninstall it first; this test never runs beside a real installation"
Assert-That (-not (Test-RunningMark)) "a copy in $installDir is running; stop it first"

Remove-Scratch
New-Item -ItemType Directory -Force $scratch | Out-Null
$updates = Join-Path $scratch 'up dates'
New-Item -ItemType Directory -Force $updates | Out-Null
$note = Join-Path $updates 'reixa-setup-pending.txt'
$common = $silent + @("/DIR=`"$installDir`"", '/TASKS=desktopicon')
$previousConfig = $env:REIXA_DATA
$env:REIXA_DATA = $configDir
$running = $null
$passed = $false
try {
    Invoke-Setup ($common + '/CURRENTUSER' + "/LOG=`"$scratch\install.log`"") $Installer
    Test-Installed
    Write-Output 'install: ok'

    Invoke-Setup ($common + "/LOG=`"$scratch\reinstall.log`"") $Installer
    Test-Installed
    Write-Output 'reinstall: ok'

    # Setup asks a running copy to quit, and it does so cleanly.
    $running = Start-Installed
    Invoke-Setup ($common + "/LOG=`"$scratch\over-running.log`"") $Installer
    Assert-That ($running.WaitForExit(10000)) 'setup left the running copy running'
    Assert-That ($running.ExitCode -eq 0) "the running copy ended with $($running.ExitCode), not a clean quit"
    Test-Installed
    Write-Output 'reinstall over a running copy: ok'

    # Another program that has the file open, as an antivirus or a backup does, is none of Setup's business.
    $reading = "`$f = [IO.File]::Open('$exePath', 'Open', 'Read', 'ReadWrite, Delete'); 'open' | Set-Content '$scratch\reading'; Start-Sleep 120"
    $reader = Start-Process powershell -ArgumentList '-NoProfile', '-Command', "`"$reading`"" -WindowStyle Hidden -PassThru
    try {
        $deadline = (Get-Date).AddSeconds(30)
        while (-not (Test-Path "$scratch\reading") -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
        Assert-That (Test-Path "$scratch\reading") 'the reading program never opened the file'
        Invoke-Setup ($common + "/LOG=`"$scratch\over-reader.log`"") $Installer
        Assert-That (-not $reader.HasExited) 'setup closed another program that was reading the file'
    }
    finally { if (-not $reader.HasExited) { $reader.Kill() } }
    Test-Installed
    Write-Output 'reinstall while another program reads the file: ok'

    # A copy that doesn't quit when asked (its mark stands for it): Setup stops, with nothing changed.
    $stuck = New-Object Threading.Mutex($false, (Get-MarkName $installDir))
    try {
        $setup = Start-Process -FilePath $Installer -ArgumentList ($common + "/LOG=`"$scratch\stuck.log`"") -PassThru
        Assert-That ($setup.WaitForExit(120000)) 'setup didn''t give up on a copy that doesn''t quit'
        Assert-That ($setup.ExitCode -ne 0) 'setup went on although a copy was still running'
    }
    finally { $stuck.Dispose() }
    Test-Installed
    Write-Output 'reinstall over a copy that doesn''t quit stops: ok'

    # The app's own update: shortcuts written in another case, as an earlier setup could leave them.
    foreach ($shortcut in $shortcuts.Values) {
        $odd = Join-Path (Split-Path $shortcut) "$DisplayName.lnk".ToLowerInvariant()
        [IO.File]::Move($shortcut, "$shortcut.tmp")
        [IO.File]::Move("$shortcut.tmp", $odd)
    }
    $running = Start-Installed
    Set-Content -Path $note -Value 'pending'
    $setup = Start-Update 60
    Start-Sleep -Seconds 2
    Assert-That (-not $setup.HasExited) 'setup didn''t wait for the closing copy'
    Assert-That (-not $running.HasExited) 'setup closed the copy instead of waiting for it'
    Stop-Installed $running
    Assert-That ($setup.WaitForExit(120000)) 'the update''s setup didn''t finish'
    Assert-That ($setup.ExitCode -eq 0) "the update's setup exited with $($setup.ExitCode)"
    Assert-That (-not (Test-Path $note)) 'setup left the update''s note'
    Test-Installed
    foreach ($shortcut in $shortcuts.Values) {
        # Listed, not asked for by path: only a listing gives the spelling on disk.
        $onDisk = (Get-ChildItem (Split-Path $shortcut) -Filter (Split-Path $shortcut -Leaf)).Name
        Assert-That ($onDisk -ceq (Split-Path $shortcut -Leaf)) "a shortcut kept its old spelling: $onDisk"
    }
    $running = Wait-Reopened
    $line = @(Get-ScratchCopies)[0].CommandLine
    Assert-That ($line -like '*--minimized*') "the app didn't come back in the tray: $line"
    Write-Output 'the app''s own update: waits for the copy, renews the shortcuts, deletes the note, reopens the app: ok'

    # A copy that doesn't close in time: Setup stops before changing anything, keeps the note, and the copy runs on.
    Set-Content -Path $note -Value 'pending'
    $setup = Start-Update 2
    Assert-That ($setup.WaitForExit(60000)) 'the update''s setup didn''t give up'
    Assert-That ($setup.ExitCode -ne 0) 'setup went on although the copy was still running'
    Assert-That (Test-Path $note) 'setup deleted the note of an update it didn''t finish'
    Assert-That (-not $running.HasExited) 'setup closed the copy although it gave up'
    Stop-Installed $running
    $deadline = (Get-Date).AddSeconds(10)
    while ((Test-RunningMark) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
    Remove-Item $note
    Write-Output 'the app''s own update gives up on a copy that doesn''t close, keeps the note: ok'

    # Uninstall refuses while the program runs, and leaves everything in place.
    $running = Start-Installed
    Assert-That ((Invoke-Uninstall) -ne 0) 'the uninstaller went ahead while the program was running'
    Test-Installed
    Stop-Installed $running
    Write-Output 'uninstall refused while running: ok'

    # What an interrupted update leaves beside the program goes with the uninstall too.
    foreach ($suffix in '.old', '.new', '.probe') { Set-Content -Path "$exePath$suffix" -Value 'left by an update' }
    Set-Content -Path (Join-Path $installDir 'reixa-update-setup-9.9.9.exe') -Value 'left by an all-users update'
    # The logon entry of a portable copy elsewhere is not this installation's to remove.
    Set-ItemProperty -Path $RunKey -Name $DisplayName -Value '"C:\elsewhere\reixa.exe" --minimized'
    Test-Uninstall
    Assert-That ([bool](Get-LogonEntry)) 'the uninstaller removed another copy''s logon entry'
    Write-Output 'uninstall leaves another copy''s logon entry: ok'

    Invoke-Setup ($common + '/CURRENTUSER' + "/LOG=`"$scratch\again.log`"") $Installer
    Set-ItemProperty -Path $RunKey -Name $DisplayName -Value "`"$exePath`" --minimized"
    Test-Uninstall
    Assert-That (-not (Get-LogonEntry)) 'the uninstaller left its logon entry'
    Write-Output 'uninstall leaves nothing: ok'

    $me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if ($me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        Test-AllUsers
        Write-Output 'install for all users by default, and uninstall: ok'
    }
    else { Write-Warning 'the all-users install was not tested: it needs administrator rights' }
    $passed = $true
}
finally {
    Remove-LogonEntry
    Stop-Installed $running
    Stop-ScratchCopies
    # A failure part-way leaves a real record and shortcuts: take them away again.
    if (Test-Path $uninstaller) {
        Invoke-Uninstall | Out-Null
        Start-Sleep -Seconds 2
    }
    $env:REIXA_DATA = $previousConfig
    # A failure keeps Setup's logs, which the scratch folder would take with it.
    if (-not $passed) {
        $kept = Join-Path $buildRoot 'installer-test-logs'
        New-Item -ItemType Directory -Force $kept | Out-Null
        try { Get-ChildItem $scratch -Filter '*.log' -Recurse -ErrorAction Stop | Copy-Item -Destination $kept -ErrorAction Stop }
        catch { Write-Warning "Setup's logs couldn't be kept: $_" }
        Write-Output "Setup's logs are kept in $kept"
    }
    # Said, not thrown: an error here would replace the failure that brought the test here.
    try { Remove-Scratch } catch { Write-Warning "the scratch folder couldn't be removed: $_" }
}
Write-Output "installer test passed: $Installer"
