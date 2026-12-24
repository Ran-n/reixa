/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 17:10:49.010956
+ Revised: 	2026/12/24 23:35:34.642595
*/

//! An installed copy updates through its installer, so the shortcuts, the uninstaller and the
//! installed-app record are renewed with the program. The verified setup is kept until the app
//! closes, then run without a window; it waits for this copy to end, installs, and reopens the app
//! as it was: with its window, or in the tray.
//! A note left beside it says a setup was started: a setup of one user's deletes it when it finishes,
//! so a note still there at the next start of the old version means the setup stopped part-way. An
//! administrator's setup keeps its files in the program's folder and leaves that note to the app.

use std::path::{Path, PathBuf};

use semver::Version;

use crate::registration::InstalledFor;

/// Every setup run with no window and no question: an error ends it instead of asking.
const SILENT: [&str; 3] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];

/// How long the setup waits for the closing copy to end, in seconds. It ends in a second or two;
/// past this the setup stops, changing nothing, and reopens the app.
const QUIT_WAIT_SECONDS: u32 = 60;

/// How the app comes back once the setup ends: as it was when it closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reopen {
    Window,
    Tray,
}

impl Reopen {
    fn word(self) -> &'static str {
        match self {
            Reopen::Window => "window",
            Reopen::Tray => "tray",
        }
    }
}

/// What the setup does about the copy that is running in the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningCopy {
    /// It is closing to update: wait for it to end by itself.
    WaitForItToQuit,
    /// It stays open: close it the way any reinstall does.
    CloseIt,
}

/// One silent run of the setup.
#[derive(Debug, Clone, Copy)]
pub struct SetupRun<'a> {
    /// The folder the installed copy is in: the setup installs there, whatever it remembers.
    pub folder: &'a Path,
    /// Setup's own log, kept for a failure.
    pub log: &'a Path,
    /// The file the setup deletes when it finishes: the note, or an administrator's setup's process id.
    pub note: &'a Path,
    pub reopen: Reopen,
    pub running: RunningCopy,
    /// Said to the setup, which would otherwise look for itself, and with both an all-users record and this
    /// user's it would take its default (all users) for either copy.
    pub installed_for: InstalledFor,
}

impl SetupRun<'_> {
    /// The setup's command line. `/WAITQUIT` makes it wait for the running copy to end before it
    /// replaces anything. `/REOPEN` starts the app again when the setup ends, finished or not.
    pub fn arguments(&self) -> Vec<String> {
        let mut arguments: Vec<String> = SILENT.iter().map(|flag| (*flag).to_owned()).collect();
        arguments.push(mode_switch(self.installed_for).to_owned());
        arguments.push(format!("/DIR={}", self.folder.display()));
        arguments.push(format!("/LOG={}", self.log.display()));
        arguments.push(format!("/PENDING={}", self.note.display()));
        if self.running == RunningCopy::WaitForItToQuit {
            arguments.push(format!("/WAITQUIT={QUIT_WAIT_SECONDS}"));
        }
        arguments.push(format!("/REOPEN={}", self.reopen.word()));
        arguments
    }
}

/// Setup's own switch for the mode a copy was installed in.
fn mode_switch(installed_for: InstalledFor) -> &'static str {
    match installed_for {
        InstalledFor::OneUser => "/CURRENTUSER",
        InstalledFor::AllUsers => "/ALLUSERS",
    }
}

/// The log of an administrator's setup, in the program's own folder: another program could make a link of the user's
/// download folder, and lead an administrator's files elsewhere.
pub const ADMIN_LOG: &str = "reixa-update-setup.log";
/// The process id of an administrator's setup, beside its log. The setup deletes it when it finishes; the name must
/// equal `StartedFile` in `packaging/windows/reixa.iss`.
pub const ADMIN_PID: &str = "reixa-setup.pid";

/// The note's name in the download folder. Not a download's name, so the age-based clean-up
/// leaves it: it is read and deleted at the next start.
pub const PENDING_NOTE: &str = "reixa-setup-pending.txt";

/// What the note says: which version the setup was installing, its release page, its log, and the
/// setup's process id once it has started (a fourth line, written after the start).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSetup {
    pub version: Version,
    pub page: String,
    pub log: PathBuf,
    pub pid: Option<u32>,
}

impl PendingSetup {
    /// One line each: version, page, log, and the process id when there is one.
    pub fn to_text(&self) -> String {
        let mut text = format!("{}\n{}\n{}\n", self.version, self.page, self.log.display());
        if let Some(pid) = self.pid {
            text.push_str(&format!("{pid}\n"));
        }
        text
    }

    /// The note read back; `None` for anything else, which the caller logs and deletes.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines().map(str::trim);
        let version = Version::parse(lines.next()?).ok()?;
        let page = lines.next().filter(|page| page.starts_with("https://"))?.to_owned();
        let log = PathBuf::from(lines.next().filter(|log| !log.is_empty())?);
        // A process id that doesn't read as a number is no id at all; the rest of the note still counts.
        let pid = lines.next().and_then(|line| line.parse().ok());
        Some(Self { version, page, log, pid })
    }
}

/// What every kept setup's name starts with.
pub(super) const STAGED_PREFIX: &str = "reixa-update-setup-";

/// The setup's download name in the download folder; downloads' age-based clean-up removes it later.
pub fn staged_setup_name(version: &Version) -> String {
    format!("{STAGED_PREFIX}{version}.exe")
}

/// Its log's name, beside it.
pub fn setup_log_name(version: &Version) -> String {
    format!("{}setup-{version}.log", super::DOWNLOAD_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_runs_silent_into_the_running_folder_and_waits_for_the_copy() {
        let run = SetupRun {
            folder: Path::new(r"C:\Users\x\AppData\Local\Programs\reixa"),
            log: Path::new(r"C:\cache\updates\setup.log"),
            note: Path::new(r"C:\cache\updates\reixa-setup-pending.txt"),
            reopen: Reopen::Tray,
            running: RunningCopy::WaitForItToQuit,
            installed_for: InstalledFor::OneUser,
        };
        assert_eq!(
            run.arguments(),
            [
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CURRENTUSER",
                r"/DIR=C:\Users\x\AppData\Local\Programs\reixa",
                r"/LOG=C:\cache\updates\setup.log",
                r"/PENDING=C:\cache\updates\reixa-setup-pending.txt",
                "/WAITQUIT=60",
                "/REOPEN=tray",
            ]
        );
        let other =
            SetupRun { running: RunningCopy::CloseIt, installed_for: InstalledFor::AllUsers, ..run }.arguments();
        assert_eq!(other[3], "/ALLUSERS");
        assert!(!other.iter().any(|argument| argument.starts_with("/WAITQUIT")), "{other:?}");
    }

    #[test]
    fn the_note_reads_back_what_was_written() {
        let note = PendingSetup {
            version: Version::parse("1.2.0").unwrap(),
            page: "https://github.com/Ran-n/reixa/releases/tag/v1.2.0".to_owned(),
            log: PathBuf::from(r"C:\cache\updates\reixa-update-setup-1.2.0.log"),
            pid: None,
        };
        assert_eq!(PendingSetup::parse(&note.to_text()), Some(note.clone()));
        assert_eq!(PendingSetup::parse(&note.to_text().replace('\n', "\r\n")), Some(note.clone()));
        let started = PendingSetup { pid: Some(4242), ..note };
        assert_eq!(PendingSetup::parse(&started.to_text()), Some(started));
    }

    #[test]
    fn a_damaged_note_is_not_read() {
        for text in ["", "1.2.0", "not a version\nhttps://x\nlog", "1.2.0\nhttp://plain\nlog", "1.2.0\nhttps://x\n"] {
            assert_eq!(PendingSetup::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_setup_and_its_log_are_cleaned_like_downloads() {
        let version = Version::parse("1.2.0").unwrap();
        assert_eq!(staged_setup_name(&version), "reixa-update-setup-1.2.0.exe");
        assert_eq!(setup_log_name(&version), "reixa-update-setup-1.2.0.log");
        assert!(STAGED_PREFIX.starts_with(super::super::DOWNLOAD_PREFIX), "cleaned like a download");
        assert!(!PENDING_NOTE.starts_with(super::super::DOWNLOAD_PREFIX));
    }
}
