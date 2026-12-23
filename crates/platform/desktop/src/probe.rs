/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.357114
+ Revised: 	2026/12/23 21:48:07.951180
*/

//! Whether this user may write beside the program. Only "access denied" means the folder needs an
//! administrator; any other failure is returned as it is.

use std::fs::OpenOptions;
use std::io;
use std::path::Path;

use crate::swap::{PROBE, sibling};

/// Creates and then removes a file beside `program`. An `Err` is the refusal (`PermissionDenied`
/// for access denied) or another failure, unchanged.
pub fn probe_beside(program: &Path) -> io::Result<()> {
    let probe = sibling(program, PROBE);
    // A leftover from an earlier crash would make the create below fail; clear it first. One that
    // can't be removed is the answer itself: its error (access denied included) is returned.
    match std::fs::remove_file(&probe) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(target: "reixa::update", %error, "an old write test file couldn't be removed");
            return Err(error);
        }
    }
    OpenOptions::new().write(true).create_new(true).open(&probe)?;
    std::fs::remove_file(&probe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_writable_folder_passes_and_leaves_nothing_behind() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("reixa.exe");
        probe_beside(&program).unwrap();
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_missing_folder_is_reported_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("no-such-folder").join("reixa.exe");
        assert_eq!(probe_beside(&program).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[cfg(windows)]
    #[test]
    fn an_old_write_test_file_that_cant_be_removed_is_the_answer() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("reixa.exe");
        // Held open with no sharing, the old file can't be removed.
        let held =
            OpenOptions::new().write(true).create_new(true).share_mode(0).open(sibling(&program, PROBE)).unwrap();
        let answer = probe_beside(&program);
        drop(held);
        const SHARING_VIOLATION: i32 = 32;
        assert_eq!(answer.unwrap_err().raw_os_error(), Some(SHARING_VIOLATION));
    }
}
