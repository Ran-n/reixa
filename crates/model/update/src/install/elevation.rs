/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.743531
+ Revised: 	2026/12/24 22:25:33.097501
*/

//! Choosing how the program is replaced: directly, or through the administrator's copy of this
//! program (`--replace-installed <download>`), and reading that copy's exit code and note.

use std::io;
use std::path::Path;

use reixa_desktop::sibling;

use crate::install::reason::{Note, take_note};
use crate::install::{InstallError, Staged};
use crate::registration::InstalledFor;

/// The helper's argument: `reixa --replace-installed <download>`. The download's signature
/// and the program are found by the helper itself, so nothing else is passed.
pub const REPLACE_FLAG: &str = "--replace-installed";
/// The helper exits 0 when it is done.
pub const EXIT_DONE: u32 = 0;
/// The helper exits 1 when it could not replace the program; its note says why.
pub const EXIT_FAILED: u32 = 1;
/// The helper exits 3 when the program was replaced but the all-users record wasn't updated. Not
/// 2: that is the usage error's code, which must never read as a swap.
pub const EXIT_SWAPPED: u32 = 3;
/// Where the app puts the download's signature so the administrator's copy can check it.
const SIGNATURE_SUFFIX: &str = ".minisig";

/// How the program gets replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// This user may write beside the program.
    Direct,
    /// Only an administrator may: the helper runs elevated.
    Elevated,
}

/// Chooses the route from the write probe. Only "access denied" means an administrator is needed;
/// any other failure is returned as it is, so it is reported rather than hidden behind a prompt.
pub fn route(probe: io::Result<()>) -> io::Result<Route> {
    match probe {
        Ok(()) => Ok(Route::Direct),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Ok(Route::Elevated),
        Err(error) => Err(error),
    }
}

/// The route for an installed copy's setup. The administrator's run installs for all users, so one user's own
/// copy never takes it: it may be answered by another account, and it would change whose copy this is.
pub fn setup_route(probe: io::Result<()>, installed_for: InstalledFor) -> io::Result<Route> {
    match (route(probe)?, installed_for) {
        (Route::Elevated, InstalledFor::OneUser) => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "this user can't write to the folder of their own copy",
        )),
        (way, _) => Ok(way),
    }
}

/// The helper's arguments after the program name.
pub fn helper_arguments(download: &Path) -> Vec<String> {
    vec![REPLACE_FLAG.to_owned(), download.to_string_lossy().into_owned()]
}

/// Writes `bytes` into a file created fresh at `path`: whatever stands there (a leftover, or a
/// link) is removed first, never written through.
fn write_fresh(path: &Path, bytes: &[u8]) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    io::Write::write_all(&mut file, bytes)
}

/// Runs the helper for a verified download. The download's signature is written beside it first,
/// so the helper can check it; both files are removed or consumed afterwards. `run` starts the
/// program with the arguments, elevated, and returns its exit code.
pub fn run_elevated_replace(
    program: &Path,
    file: &dyn Staged,
    run: &dyn Fn(&Path, &[String]) -> io::Result<u32>,
) -> Result<(), InstallError> {
    let signature = sibling(file.path(), SIGNATURE_SUFFIX);
    write_fresh(&signature, file.signature().as_bytes()).map_err(|error| {
        InstallError::Replace(format!("the signature couldn't be saved beside the download: {error}"))
    })?;
    let result = run(program, &helper_arguments(file.path()));
    if let Err(error) = std::fs::remove_file(&signature) {
        tracing::warn!(target: "reixa::update", %error, "the signature copy couldn't be removed");
    }
    let note = take_note(file.path()).unwrap_or_else(|error| {
        tracing::warn!(target: "reixa::update", %error, "the administrator's note couldn't be read");
        None
    });
    elevated_outcome(result, note)
}

/// Reads the elevated run's result: the exit code, or the error that stopped it from starting.
/// Exit 3 still counts as installed (the new program is in place), so it is logged and let through.
pub fn elevated_outcome(result: io::Result<u32>, note: Option<Note>) -> Result<(), InstallError> {
    let (reason, detail) = note.map_or((None, String::new()), |note| (note.reason, note.detail));
    match result {
        Ok(EXIT_DONE) => {
            tracing::info!(target: "reixa::update", "the administrator step replaced the program");
            Ok(())
        }
        Ok(EXIT_SWAPPED) => {
            tracing::warn!(target: "reixa::update", %detail, "the program was replaced, but the all-users record wasn't updated");
            Ok(())
        }
        Ok(EXIT_FAILED) => {
            let detail = if detail.is_empty() {
                "the administrator step stopped without leaving its reason".to_owned()
            } else {
                detail
            };
            Err(InstallError::Administrator { reason, detail })
        }
        Ok(code) => Err(InstallError::Administrator {
            reason: None,
            detail: format!("the administrator step ended with code {code}"),
        }),
        Err(error) if elevation_declined(&error) => Err(InstallError::NoPermission),
        Err(error) => Err(InstallError::Replace(format!("the administrator step couldn't run: {error}"))),
    }
}

/// Whether an elevated start failed because the user said no to the prompt.
pub fn elevation_declined(error: &io::Error) -> bool {
    error.raw_os_error() == Some(reixa_desktop::ERROR_CANCELLED)
}

#[cfg(test)]
mod tests;
