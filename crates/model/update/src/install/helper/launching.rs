/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:11:57.804155
+ Revised: 	2026/12/24 23:47:31.479467
*/

//! The setup branch of the administrator's run. A setup's checked bytes are written into the
//! program's folder (an administrator's place) and started detached with the installer's own
//! switches. The helper doesn't wait for it: the setup waits for the closing copy to end, and that
//! copy ends only after this helper has. The setup's log and process id stay in the same folder, so
//! the app can tell a setup still running from one that stopped.
//!
//! So do its temporary files. An installer unpacks its second stage into the temporary folder and runs
//! it from there as an administrator, and in the user's own any program of theirs could put another file in its place.

use std::io;
use std::path::{Path, PathBuf};

use semver::Version;

use super::{HelperPorts, Refusal, Scene, discard, home, write_checked};
use crate::install::reason::HelperReason;
use crate::install::{ADMIN_LOG, ADMIN_PID, Reopen, RunningCopy, STAGED_PREFIX, SetupRun, staged_setup_name};
use crate::registration::InstalledFor;

/// The setup's temporary files, in the program's folder.
const TEMP: &str = "reixa-update-temp";

/// An empty folder for them, with the program folder's permissions; what an earlier setup left there goes.
fn fresh_temp(folder: &Path) -> io::Result<PathBuf> {
    let temp = folder.join(TEMP);
    match std::fs::remove_dir_all(&temp) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::fs::create_dir(&temp)?;
    Ok(temp)
}

/// Whether a setup of an earlier update still runs from the folder: Windows lets nobody open a running program for
/// writing. What it left once it ended opens, and one that isn't there isn't running.
fn setup_running(folder: &Path) -> io::Result<bool> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !(name.starts_with(STAGED_PREFIX) && name.ends_with(".exe") && entry.file_type()?.is_file()) {
            continue;
        }
        match std::fs::OpenOptions::new().write(true).open(entry.path()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Ok(true),
            _ => {}
        }
    }
    Ok(false)
}

/// Writes the checked setup into the program's folder and starts it for all users: only their copy comes here.
/// One that doesn't start is removed, so nothing is left to run later.
pub fn start_setup(bytes: &[u8], scene: &Scene, ports: &HelperPorts, version: &Version) -> Result<(), Refusal> {
    let folder = home(scene);
    // Its log, process id and temporary files are the ones this run would clear.
    match setup_running(folder) {
        Ok(false) => {}
        Ok(true) => return Err(Refusal::new(HelperReason::Busy, "the setup of an earlier update is still running")),
        Err(error) => return Err(Refusal::new(HelperReason::Setup, format!("the program's folder: {error}"))),
    }
    let temp = fresh_temp(folder)
        .map_err(|error| Refusal::new(HelperReason::Setup, format!("no safe temporary folder: {error}")))?;
    let copy = folder.join(staged_setup_name(version));
    write_checked(&copy, bytes)
        .map_err(|error| Refusal::new(HelperReason::Setup, format!("the setup couldn't be written: {error}")))?;
    let started = folder.join(ADMIN_PID);
    let run = SetupRun {
        folder,
        log: &folder.join(ADMIN_LOG),
        note: &started,
        reopen: Reopen::Window,
        running: RunningCopy::WaitForItToQuit,
        installed_for: InstalledFor::AllUsers,
    };
    let pid = ports.setup.launch(&copy, &run.arguments(), &temp).map_err(|error| {
        discard(&copy);
        Refusal::new(HelperReason::Setup, format!("the setup couldn't be started: {error}"))
    })?;
    tracing::info!(target: "reixa::update", %version, pid, "the setup was started");
    // The setup runs from this copy, so the copy goes at the restart, like the replaced program.
    if let Err(error) = ports.ops.delete_at_restart(&copy) {
        tracing::warn!(target: "reixa::update", %error, "the setup's copy couldn't be scheduled for removal");
    }
    // The setup runs either way; only the app's view of it depends on this.
    if let Err(error) = write_checked(&started, pid.to_string().as_bytes()) {
        tracing::warn!(target: "reixa::update", %error, "the setup's process id couldn't be noted");
    }
    Ok(())
}
