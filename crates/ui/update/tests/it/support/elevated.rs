/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:40:46.039410
+ Revised: 	2026/12/23 21:48:23.225269
*/

//! The old copy's uninstaller as a test sees it: the elevated run is a fake that records the call and answers.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use reixa_ui_update::ElevatedRun;

/// How the old copy's uninstaller answers the elevated run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uninstall {
    /// exit code 0: the copy is removed
    Removed,
    /// the uninstaller exits with an error code
    Failed,
    /// the user said no to the administrator prompt (ERROR_CANCELLED)
    Declined,
}

/// The elevated runs a test made: the program and its arguments, in order.
pub type ElevatedCalls = Arc<Mutex<Vec<(PathBuf, Vec<String>)>>>;

/// A stand-in for the elevated run: it records each call and answers as the test's uninstaller did.
pub fn fake_elevated(answer: Uninstall, calls: ElevatedCalls) -> ElevatedRun {
    Arc::new(move |program: &Path, arguments: &[String]| -> io::Result<u32> {
        calls.lock().expect("the calls").push((program.to_path_buf(), arguments.to_vec()));
        match answer {
            Uninstall::Removed => Ok(0),
            Uninstall::Failed => Ok(1),
            Uninstall::Declined => Err(io::Error::from_raw_os_error(1223)),
        }
    })
}
