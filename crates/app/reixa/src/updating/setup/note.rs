/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:12:00.838260
+ Revised: 	2026/12/25 01:24:47.519891
*/

//! The pending note the installer leaves: what it says about a setup that stopped, and whether a setup
//! still running is one that stopped. The note of one user's setup is written before it starts, gains its
//! process id, and is deleted by the setup when it finishes. An administrator's setup has its process id in the
//! program's folder; its note is written once it has started, and the new version removes it at its first start.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use reixa_desktop::{ProcessState, create_fresh, process_since};
use reixa_update::{ADMIN_PID, PENDING_NOTE, PendingSetup};
use semver::Version;

const LOG: &str = "reixa::update";
/// Where a stopped setup's log is kept, out of the downloads' age-based clean-up while its offer shows.
const FAILED_LOG: &str = "reixa-failed-setup.log";
/// The most read of a note or a process id's file: both are a few short lines, and other programs may write them.
const READ_LIMIT: u64 = 2048;
/// How long an administrator's setup may take: a minute's wait for the app to close, and the installation. A process this
/// one may not look at counts as that setup only so long after its id was written.
const SETUP_TAKES: Duration = Duration::from_secs(10 * 60);

/// Writes the note, as a file created fresh.
pub(super) fn write_note(note: &Path, pending: &PendingSetup) -> io::Result<()> {
    create_fresh(note)?.write_all(pending.to_text().as_bytes())
}

/// Adds the started setup's process id to the note, so a setup still running isn't read as stopped.
/// A failure is logged: the setup runs regardless, and only the app's view of it depends on the note.
pub(super) fn note_pid(note: &Path, pending: &PendingSetup, pid: u32) {
    if let Err(error) = write_note(note, &PendingSetup { pid: Some(pid), ..pending.clone() }) {
        log::warn!(target: LOG, "the installer's process id couldn't be noted: {error}");
    }
}

/// The setup that stopped before it finished, from the note it left. A note for the running version
/// or an older one is from a setup that finished and only failed to delete it. A note whose setup is
/// still running is left in place: that setup is not stopped. `home` is the program's folder, where an
/// administrator's setup keeps its process id; `None` for a portable copy, which shares the download folder with the
/// installed one and leaves its note alone, as it does one of a copy installed elsewhere.
pub fn failed_setup(updates: &Path, home: Option<&Path>, running: &Version) -> Option<PendingSetup> {
    let home = home?;
    let note = updates.join(PENDING_NOTE);
    let text = match read_start(&note) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!(target: LOG, "the installer's note couldn't be read: {error}");
            return None;
        }
    };
    let Some(pending) = PendingSetup::parse(&text) else {
        remove_note(&note);
        log::warn!(target: LOG, "the installer's note was damaged; it was removed");
        return None;
    };
    if !is_from_this_copy(&pending, updates, home) {
        log::info!(target: LOG, "the installer's note is another copy's; it stays");
        return None;
    }
    if pending.version <= *running {
        remove_note(&note);
        log::info!(target: LOG, "the installer finished but left its note; removed");
        return None;
    }
    if setup_running(&note, &pending) || admin_setup_running(home) {
        log::info!(target: LOG, "the installer for {} is still running; its note stays", pending.version);
        return None;
    }
    remove_note(&note);
    log::error!(target: LOG, "the installer for {} stopped before it finished", pending.version);
    Some(PendingSetup { log: keep_log(updates, &pending.log), ..pending })
}

/// Whether the note may be of this copy's setup: its log is in the program's folder, or in the download folder, where one
/// user's setup and every setup up to 0.4.0 keep it.
fn is_from_this_copy(pending: &PendingSetup, updates: &Path, home: &Path) -> bool {
    is_in(&pending.log, updates) || is_in(&pending.log, home)
}

/// Whether a file is directly in a folder. Windows paths don't tell case.
fn is_in(file: &Path, folder: &Path) -> bool {
    file.parent().is_some_and(|parent| parent.as_os_str().eq_ignore_ascii_case(folder.as_os_str()))
}

/// Whether the note's setup is still running: its process is alive and was started no later than the
/// note was last written (the process id is written after the start). No process id means no proof of
/// a running setup, so the note counts as stopped.
fn setup_running(note: &Path, pending: &PendingSetup) -> bool {
    pending.pid.is_some_and(|pid| process_since(pid, modified(note)) == ProcessState::Running)
}

/// Whether an administrator's setup is running, from the file in the program's folder that holds its process id. No
/// file: none is.
pub(super) fn admin_setup_running(home: &Path) -> bool {
    let started = home.join(ADMIN_PID);
    let text = match read_start(&started) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return false,
        Err(error) => {
            log::warn!(target: LOG, "the administrator's installer's process id couldn't be read: {error}");
            return false;
        }
    };
    let Ok(pid) = text.trim().parse() else { return false };
    let written = modified(&started);
    let age = SystemTime::now().duration_since(written).unwrap_or_default();
    counts_as_setup(process_since(pid, written), age)
}

/// Whether what holds a setup's process id, written `age` ago, is that setup. One that runs as another account is hidden
/// from this one.
fn counts_as_setup(state: ProcessState, age: Duration) -> bool {
    match state {
        ProcessState::Running => true,
        ProcessState::Hidden => age < SETUP_TAKES,
        ProcessState::Ended => false,
    }
}

/// When a file was last written; now, when that can't be read.
fn modified(path: &Path) -> SystemTime {
    std::fs::metadata(path).and_then(|meta| meta.modified()).unwrap_or_else(|error| {
        log::warn!(target: LOG, "a file of the installer's has no readable time: {error}");
        SystemTime::now()
    })
}

/// The start of a small file, as text.
fn read_start(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    File::open(path)?.take(READ_LIMIT).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The stopped setup's log under a name the clean-up leaves; where it was when it can't be moved. An administrator's
/// stays in the program's folder.
fn keep_log(updates: &Path, log: &Path) -> PathBuf {
    if !is_in(log, updates) {
        return log.to_owned();
    }
    let kept = updates.join(FAILED_LOG);
    match std::fs::rename(log, &kept) {
        Ok(()) => kept,
        Err(error) if error.kind() == io::ErrorKind::NotFound => log.to_owned(),
        Err(error) => {
            log::warn!(target: LOG, "the failed installer's log couldn't be kept: {error}");
            log.to_owned()
        }
    }
}

/// A note for a setup that never started would be read at the next start as one that stopped part-way.
pub(super) fn discard_note(note: &Path) {
    remove_note(note);
}

/// Removes the note; a note that is already gone is nothing to report.
fn remove_note(note: &Path) {
    match std::fs::remove_file(note) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => log::warn!(target: LOG, "the installer's note couldn't be removed: {error}"),
    }
}

#[cfg(test)]
mod tests;
