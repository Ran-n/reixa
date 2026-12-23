/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:12:00.838260
+ Revised: 	2026/12/23 21:47:56.003744
*/

//! The pending note the installer leaves: what it says about a setup that stopped, and whether a setup
//! still running is one that stopped. The note is written before a setup starts and gains the setup's process
//! id once it has started; the setup deletes it when it finishes.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use reixa_desktop::{create_fresh, process_running_since};
use reixa_update::{PENDING_NOTE, PendingSetup};
use semver::Version;

const LOG: &str = "reixa::update";
/// Where a stopped setup's log is kept, out of the downloads' age-based clean-up while its offer shows.
const FAILED_LOG: &str = "reixa-failed-setup.log";

/// Adds the started setup's process id to the note, so a setup still running isn't read as stopped.
/// A failure is logged: the setup runs regardless, and only the app's view of it depends on the note.
pub(super) fn note_pid(note: &Path, pending: &PendingSetup, pid: u32) {
    let started = PendingSetup { pid: Some(pid), ..pending.clone() };
    let written = create_fresh(note).and_then(|mut file| file.write_all(started.to_text().as_bytes()));
    if let Err(error) = written {
        log::warn!(target: LOG, "the installer's process id couldn't be noted: {error}");
    }
}

/// The setup that stopped before it finished, from the note it left. A note for the running version
/// or an older one is from a setup that finished and only failed to delete it. A note whose setup is
/// still running is left in place: that setup is not stopped.
pub fn failed_setup(updates: &Path, running: &Version) -> Option<PendingSetup> {
    let note = updates.join(PENDING_NOTE);
    let text = match std::fs::read_to_string(&note) {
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
    if pending.version <= *running {
        remove_note(&note);
        log::info!(target: LOG, "the installer finished but left its note; removed");
        return None;
    }
    if setup_running(&note, &pending) {
        log::info!(target: LOG, "the installer for {} is still running; its note stays", pending.version);
        return None;
    }
    remove_note(&note);
    log::error!(target: LOG, "the installer for {} stopped before it finished", pending.version);
    Some(PendingSetup { log: keep_log(updates, &pending.log), ..pending })
}

/// Whether the note's setup is still running: its process is alive and was started no later than the
/// note was last written (the process id is written after the start). No process id means no proof of
/// a running setup, so the note counts as stopped.
fn setup_running(note: &Path, pending: &PendingSetup) -> bool {
    let Some(pid) = pending.pid else {
        return false;
    };
    let written = std::fs::metadata(note).and_then(|meta| meta.modified()).unwrap_or_else(|error| {
        log::warn!(target: LOG, "the installer's note has no readable time: {error}");
        SystemTime::now()
    });
    process_running_since(pid, written)
}

/// The stopped setup's log under a name the clean-up leaves; where it was when it can't be moved.
fn keep_log(updates: &Path, log: &Path) -> PathBuf {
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
