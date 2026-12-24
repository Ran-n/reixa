/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.902833
+ Revised: 	2026/12/24 23:19:08.702590
*/

//! The administrator's run, `reixa --replace-installed <download>`, handled in `main` before any
//! window, log file or lock. It logs to the terminal only, and trusts nothing it is given: the
//! signature decides (see the model's helper). Its exit code is the report.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use reixa_desktop::{StdOps, launch_detached_with_temp};
use reixa_update::signature::built_in_keys;
use reixa_update::{Build, HelperPorts, Scene, SetupLauncher, Trust, build, current_version, run_helper};

use super::record::WindowsRecord;

/// Starts a verified setup detached: it outlives this run, and its process id goes back to the helper
/// for the note.
struct DetachedSetup;

impl SetupLauncher for DetachedSetup {
    fn launch(&self, program: &Path, arguments: &[String], temp: &Path) -> io::Result<u32> {
        launch_detached_with_temp(program, arguments, temp)
    }
}

/// The exit code for a call the helper refuses before it starts. Not the usage error's 2, so a
/// script can tell the two apart.
const EXIT_BAD_ARGUMENTS: u8 = 1;

/// Runs the helper for `download` (the argument after the replace flag) and returns its exit code.
pub fn replace_installed(download: Option<PathBuf>) -> ExitCode {
    match run(download) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("reixa: {message}");
            ExitCode::from(EXIT_BAD_ARGUMENTS)
        }
    }
}

fn run(download: Option<PathBuf>) -> Result<u8, String> {
    let download = download.ok_or("the administrator's run needs the path of the download")?;
    let Build::Release(target) = build() else {
        return Err("this copy wasn't built as a release, so it doesn't replace itself".to_owned());
    };
    let program = std::env::current_exe().map_err(|error| format!("the program's own path is unknown: {error}"))?;
    // The folder the download is in, not this account's own: approving the prompt with another
    // administrator's password runs the helper as that account.
    let folder = download.parent().map(PathBuf::from).ok_or("the download has no folder")?;
    let keys = built_in_keys();
    let current = current_version();
    let record = WindowsRecord::all_users();
    let scene = Scene { program: &program, folder: &folder };
    let trust = Trust { keys: &keys, current: &current, target };
    let ports = HelperPorts { ops: &StdOps, record: &record, setup: &DetachedSetup };
    let code = run_helper(&download, &scene, &trust, &ports).code();
    Ok(u8::try_from(code).unwrap_or(EXIT_BAD_ARGUMENTS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_arguments_exit_one() {
        assert_eq!(replace_installed(None), ExitCode::from(1));
    }
}
