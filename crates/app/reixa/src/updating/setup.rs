/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:20.153709
+ Revised: 	2026/12/25 01:24:47.483121
*/

//! An installed copy updates through its installer, so the shortcuts, the uninstaller and the
//! installed-app record are renewed with the program. The setup waits for this copy to end, installs, and
//! reopens the app.
//!
//! One user's own copy keeps the verified setup until the app closes, then runs it without a window. The copy
//! of all users needs an administrator: its setup is started while the app is still open, by the
//! administrator's run (`super::helper`), so a no to the prompt changes nothing.
//!
//! A note in the download folder says a setup started (see `note`); one still there at the next start of the old
//! version means the setup stopped part-way, unless its process is still running.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use reixa_desktop::{copy_fresh, launch_detached_pid, run_elevated};
use reixa_update::{
    ADMIN_LOG, HelperReason, InstallError, InstalledFor, PENDING_NOTE, PendingSetup, Reopen, Replacer, RunningCopy,
    SetupRun, Staged, copy_has_hash, run_elevated_replace, setup_log_name, staged_setup_name,
};
use semver::Version;

pub use note::failed_setup;
use note::{admin_setup_running, discard_note, note_pid, write_note};

mod note;

const LOG: &str = "reixa::update";

/// A setup kept for the restart.
#[derive(Debug, Clone)]
struct Kept {
    path: PathBuf,
    blake3: String,
    signature: String,
    version: Version,
    page: String,
}

impl Staged for Kept {
    fn path(&self) -> &Path {
        &self.path
    }

    fn blake3(&self) -> &str {
        &self.blake3
    }

    fn signature(&self) -> &str {
        &self.signature
    }

    fn release(&self) -> Option<(&Version, &str)> {
        Some((&self.version, &self.page))
    }
}

/// Runs a program as an administrator and gives its exit code. A port, so that no test asks for one.
type ElevatedRun = fn(&Path, &[String]) -> io::Result<u32>;

/// The installed copy's way to update.
pub struct RunSetup {
    /// The installed program.
    program: PathBuf,
    /// Whom it is installed for, which alone decides who runs the setup.
    installed_for: InstalledFor,
    /// The download folder, where the setup, its log and the note are kept.
    updates: PathBuf,
    kept: Mutex<Option<Kept>>,
    elevate: ElevatedRun,
}

impl RunSetup {
    pub fn new(program: PathBuf, installed_for: InstalledFor, updates: PathBuf) -> Self {
        Self { program, installed_for, updates, kept: Mutex::new(None), elevate: run_elevated }
    }

    /// The folder the installed program is in.
    fn folder(&self) -> &Path {
        self.program.parent().unwrap_or_else(|| Path::new(""))
    }

    fn kept(&self) -> Option<Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// What the note says of the kept setup when it starts.
    fn pending(&self, kept: &Kept) -> PendingSetup {
        let log = match self.installed_for {
            InstalledFor::OneUser => self.updates.join(setup_log_name(&kept.version)),
            InstalledFor::AllUsers => self.folder().join(ADMIN_LOG),
        };
        PendingSetup { version: kept.version.clone(), page: kept.page.clone(), log, pid: None }
    }

    /// Starts the kept setup as this user, checked again first: the folder is the user's. Its note is written before,
    /// for the setup to delete, and removed again if it never starts.
    fn start_kept(&self, reopen: Reopen) -> io::Result<()> {
        let kept = self.kept().ok_or_else(|| io::Error::other("no setup is kept"))?;
        copy_has_hash(&kept.path, &kept.blake3)?;
        let (pending, note) = (self.pending(&kept), self.updates.join(PENDING_NOTE));
        let run = SetupRun {
            folder: self.folder(),
            log: &pending.log,
            note: &note,
            reopen,
            running: RunningCopy::WaitForItToQuit,
            installed_for: self.installed_for,
        };
        log::info!(target: LOG, "starting the installer for {}", kept.version);
        let pid = write_note(&note, &pending)
            .and_then(|()| launch_detached_pid(&kept.path, &run.arguments()))
            .inspect_err(|_| discard_note(&note))?;
        note_pid(&note, &pending, pid);
        Ok(())
    }

    /// Has an administrator's run start the kept setup, which then waits for this copy to end. The note is written only
    /// once it has started: the app may be closed while Windows still asks, and the answer be no.
    fn start_as_administrator(&self, kept: &Kept) -> Result<(), InstallError> {
        if admin_setup_running(self.folder()) {
            let detail = "the installer of an earlier update is still running".to_owned();
            return Err(InstallError::Administrator { reason: Some(HelperReason::Busy), detail });
        }
        log::info!(target: LOG, "asking an administrator to start the installer for {}", kept.version);
        run_elevated_replace(&self.program, kept, &self.elevate)?;
        // The setup runs either way; only the word of its failure depends on the note.
        if let Err(error) = write_note(&self.updates.join(PENDING_NOTE), &self.pending(kept)) {
            log::warn!(target: LOG, "the installer's note couldn't be written: {error}");
        }
        Ok(())
    }
}

fn failed(error: io::Error) -> InstallError {
    InstallError::Replace(error.to_string())
}

impl Replacer for RunSetup {
    /// Keeps a copy of the verified setup under its download name, checked against the signed hash. An all-users
    /// copy's is started at once, by an administrator.
    fn replace(&self, file: &dyn Staged) -> Result<(), InstallError> {
        let (version, page) =
            file.release().ok_or_else(|| InstallError::Replace("not a release's setup".to_owned()))?;
        let path = self.updates.join(staged_setup_name(version));
        copy_fresh(file.path(), &path).map_err(failed)?;
        copy_has_hash(&path, file.blake3()).map_err(failed)?;
        let kept = Kept {
            path,
            blake3: file.blake3().to_owned(),
            signature: file.signature().to_owned(),
            version: version.clone(),
            page: page.to_owned(),
        };
        if self.installed_for == InstalledFor::AllUsers {
            return self.start_as_administrator(&kept);
        }
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(kept);
        log::info!(target: LOG, "installer kept for the restart: {version}");
        Ok(())
    }

    /// One user's setup starts now; an administrator's is already waiting for this copy to end.
    fn restart(&self, _program: &Path, arguments: &[String]) -> io::Result<()> {
        if self.installed_for == InstalledFor::AllUsers {
            return Ok(());
        }
        let hidden = arguments.iter().any(|a| a == "--minimized");
        self.start_kept(if hidden { Reopen::Tray } else { Reopen::Window })
    }

    fn installs_on_restart(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
