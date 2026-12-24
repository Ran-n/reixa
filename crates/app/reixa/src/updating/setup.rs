/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:20.153709
+ Revised: 	2026/12/24 22:25:32.977267
*/

//! An installed copy updates through its installer, so the shortcuts, the uninstaller and the
//! installed-app record are renewed with the program. The verified setup is kept until the app
//! closes, then run without a window: it waits for this copy to end, installs, and reopens the app
//! as it was. A note beside it says a setup started and carries the setup's
//! process id; the setup deletes the note when it finishes, so a note still there at the next start
//! means it stopped part-way, unless its process is still running.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use reixa_desktop::{copy_fresh, create_fresh, launch_detached_pid, probe_beside, run_elevated};
use reixa_update::{
    InstallError, InstalledFor, PENDING_NOTE, PendingSetup, Reopen, Replacer, Route, RunningCopy, SetupRun, Staged,
    copy_has_hash, run_elevated_replace, setup_log_name, setup_route, staged_setup_name,
};
use semver::Version;

pub use note::failed_setup;
use note::{discard_note, note_pid};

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

/// The installed copy's way to update: keeps the verified setup, then starts it when the app closes.
pub struct RunSetup {
    /// The folder the installed program is in.
    folder: PathBuf,
    installed_for: InstalledFor,
    /// The download folder, where the setup, its log and the note are kept.
    updates: PathBuf,
    kept: Mutex<Option<Kept>>,
}

impl RunSetup {
    pub fn new(folder: PathBuf, installed_for: InstalledFor, updates: PathBuf) -> Self {
        Self { folder, installed_for, updates, kept: Mutex::new(None) }
    }

    fn kept(&self) -> Option<Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Starts the kept setup: checked again first (the folder is the user's), its note written before
    /// it runs, and the note removed again if it never starts. The program's own folder decides the
    /// route: a folder this user can write runs the setup directly; an all-users copy's goes through the
    /// administrator's run, which starts the same setup and writes the note's process id itself.
    fn start(&self, reopen: Reopen, program: &Path) -> io::Result<()> {
        let kept = self.kept().ok_or_else(|| io::Error::other("no setup is kept"))?;
        copy_has_hash(&kept.path, &kept.blake3)?;
        let log = self.updates.join(setup_log_name(&kept.version));
        let note = self.updates.join(PENDING_NOTE);
        let pending =
            PendingSetup { version: kept.version.clone(), page: kept.page.clone(), log: log.clone(), pid: None };
        let written = create_fresh(&note).and_then(|mut file| file.write_all(pending.to_text().as_bytes()));
        if let Err(error) = written {
            discard_note(&note);
            return Err(error);
        }
        let run = SetupRun {
            folder: &self.folder,
            log: &log,
            note: &note,
            reopen,
            running: RunningCopy::WaitForItToQuit,
            installed_for: self.installed_for,
        };
        log::info!(target: LOG, "starting the installer for {}", kept.version);
        let started = match setup_route(probe_beside(program), self.installed_for) {
            Ok(Route::Direct) => launch_direct(&kept.path, &run.arguments(), &note, &pending),
            Ok(Route::Elevated) => {
                run_elevated_replace(program, &kept, &run_elevated).map_err(|error| io::Error::other(error.to_string()))
            }
            Err(error) => Err(error),
        };
        started.inspect_err(|_| discard_note(&note))
    }
}

impl Replacer for RunSetup {
    /// Keeps a copy of the verified setup under its download name, checked against the signed hash.
    fn replace(&self, file: &dyn Staged) -> Result<(), InstallError> {
        let failed = |error: io::Error| InstallError::Replace(error.to_string());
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
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(kept);
        log::info!(target: LOG, "installer kept for the restart: {version}");
        Ok(())
    }

    /// The setup closes this copy's wait, installs and reopens the app.
    fn restart(&self, program: &Path, arguments: &[String]) -> io::Result<()> {
        let hidden = arguments.iter().any(|a| a == "--minimized");
        self.start(if hidden { Reopen::Tray } else { Reopen::Window }, program)
    }

    fn installs_on_restart(&self) -> bool {
        true
    }
}

/// Starts the setup as this user, then writes its process id into the note.
fn launch_direct(path: &Path, arguments: &[String], note: &Path, pending: &PendingSetup) -> io::Result<()> {
    let pid = launch_detached_pid(path, arguments)?;
    note_pid(note, pending, pid);
    Ok(())
}

#[cfg(test)]
mod tests;
