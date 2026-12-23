/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 09:24:06.644140
+ Revised: 	2026/12/23 21:48:02.511038
*/

//! Putting a verified file in place of the program: directly when this user may write beside it,
//! through the administrator's copy of the program otherwise. Both routes check the copy beside the
//! program against the verified hash before it is moved into place.

use std::io;
use std::path::Path;

use reixa_desktop::replace_program;

use crate::install::{InstallError, Route, Staged, route, run_elevated_replace};
use crate::signature::hashes::{Digests, digest_file};

/// The copy beside the program must hash to the verified download's BLAKE3.
pub fn copy_has_hash(copy: &Path, blake3: &str) -> io::Result<()> {
    has_blake3(&digest_file(copy)?, blake3)
}

/// Whether `digests` carry the BLAKE3 `blake3` (hex, either case); a mismatch is `InvalidData`,
/// which the swap reads as a checksum refusal.
pub fn has_blake3(digests: &Digests, blake3: &str) -> io::Result<()> {
    if digests.blake3_hex().eq_ignore_ascii_case(blake3) {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, "the copy doesn't match the signed checksum"))
    }
}

/// What the replacement is allowed to do, injected so tests never start a process or prompt.
pub struct Replacement<'a> {
    /// The write test beside the program; its result picks the route.
    pub probe: io::Result<()>,
    /// Starts the administrator's copy with its arguments and returns its exit code.
    pub run: &'a dyn Fn(&Path, &[String]) -> io::Result<u32>,
    /// Schedules the old program's removal after this process exits.
    pub schedule: &'a dyn Fn(&Path) -> io::Result<()>,
}

/// Replaces `program` with the verified file, by the route the probe chooses.
pub fn replace_program_file(program: &Path, file: &dyn Staged, ports: Replacement) -> Result<(), InstallError> {
    // Which route is logged: a system that approves administrators without asking shows no
    // prompt, and the log is then the only sign the administrator step ran.
    match route(ports.probe).map_err(|error| InstallError::Replace(error.to_string()))? {
        Route::Direct => {
            tracing::info!(target: "reixa::update", "replacing the program directly: its folder is writable");
            direct(program, file, ports.schedule)
        }
        Route::Elevated => {
            tracing::info!(target: "reixa::update", "replacing the program with administrator rights: its folder isn't writable");
            run_elevated_replace(program, file, ports.run)
        }
    }
}

fn direct(program: &Path, file: &dyn Staged, schedule: &dyn Fn(&Path) -> io::Result<()>) -> Result<(), InstallError> {
    let aside = replace_program(program, file.path(), &|copy: &Path| copy_has_hash(copy, file.blake3()))
        .map_err(|error| InstallError::Replace(error.to_string()))?;
    if let Err(error) = schedule(&aside) {
        tracing::warn!(target: "reixa::update", %error, "the old program couldn't be scheduled for deletion; it is removed at the next start");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;

    use super::*;
    use crate::signature::hashes::digest;

    struct Verified {
        path: PathBuf,
        blake3: String,
    }

    impl Staged for Verified {
        fn path(&self) -> &Path {
            &self.path
        }

        fn blake3(&self) -> &str {
            &self.blake3
        }

        fn signature(&self) -> &str {
            "unused"
        }
    }

    /// A scratch program and a download with `bytes`; the download's hash is `signed`.
    fn scene(bytes: &[u8], signed: &[u8]) -> (tempfile::TempDir, PathBuf, Verified) {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("reixa.exe");
        let download = folder.path().join("reixa-update-3");
        std::fs::write(&program, b"old version").unwrap();
        std::fs::write(&download, bytes).unwrap();
        let verified = Verified { path: download, blake3: digest(signed).blake3_hex() };
        (folder, program, verified)
    }

    fn accept(_: &Path, _: &[String]) -> io::Result<u32> {
        Ok(0)
    }

    fn ports(probe: io::Result<()>, schedule: &dyn Fn(&Path) -> io::Result<()>) -> Replacement<'_> {
        Replacement { probe, run: &accept, schedule }
    }

    #[test]
    fn a_writable_program_gets_the_verified_copy_and_its_old_copy_is_scheduled() {
        let (_folder, program, verified) = scene(b"new version", b"new version");
        let scheduled = RefCell::new(Vec::new());
        let schedule = |path: &Path| -> io::Result<()> {
            scheduled.borrow_mut().push(path.to_path_buf());
            Ok(())
        };
        replace_program_file(&program, &verified, ports(Ok(()), &schedule)).unwrap();
        assert_eq!(std::fs::read(&program).unwrap(), b"new version");
        assert_eq!(scheduled.borrow().len(), 1);
        assert!(scheduled.borrow()[0].ends_with("reixa.exe.old"));
    }

    #[test]
    fn a_copy_that_is_not_the_verified_file_is_refused_and_nothing_moves() {
        let (folder, program, verified) = scene(b"tampered", b"new version");
        let schedule = |_: &Path| -> io::Result<()> { Ok(()) };
        let error = replace_program_file(&program, &verified, ports(Ok(()), &schedule)).unwrap_err();
        assert!(matches!(error, InstallError::Replace(_)), "{error:?}");
        assert_eq!(std::fs::read(&program).unwrap(), b"old version");
        assert!(!folder.path().join("reixa.exe.old").exists());
    }

    #[test]
    fn a_failed_schedule_still_counts_as_replaced() {
        let (_folder, program, verified) = scene(b"new version", b"new version");
        let fail = |_: &Path| -> io::Result<()> { Err(io::Error::other("no scheduler")) };
        replace_program_file(&program, &verified, ports(Ok(()), &fail)).unwrap();
        assert_eq!(std::fs::read(&program).unwrap(), b"new version");
    }

    #[test]
    fn a_read_only_folder_goes_through_the_administrator_copy() {
        let (_folder, program, verified) = scene(b"new version", b"new version");
        let runs = Cell::new(0);
        let run = |_: &Path, args: &[String]| -> io::Result<u32> {
            runs.set(runs.get() + 1);
            assert_eq!(args.len(), 2);
            Ok(0)
        };
        let schedule = |_: &Path| -> io::Result<()> { Ok(()) };
        let ports = Replacement {
            probe: Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            run: &run,
            schedule: &schedule,
        };
        replace_program_file(&program, &verified, ports).unwrap();
        assert_eq!(runs.get(), 1);
        assert_eq!(std::fs::read(&program).unwrap(), b"old version", "the program itself is the helper's to replace");
    }

    #[test]
    fn a_probe_failure_other_than_access_denied_is_reported_not_elevated() {
        let (_folder, program, verified) = scene(b"new version", b"new version");
        let schedule = |_: &Path| -> io::Result<()> { Ok(()) };
        let error = replace_program_file(
            &program,
            &verified,
            ports(Err(io::Error::from(io::ErrorKind::StorageFull)), &schedule),
        )
        .unwrap_err();
        assert!(matches!(error, InstallError::Replace(_)), "{error:?}");
    }

    #[test]
    fn copy_has_hash_accepts_only_the_matching_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let copy = folder.path().join("copy");
        std::fs::write(&copy, b"abc").unwrap();
        let hash = digest(b"abc").blake3_hex();
        assert!(copy_has_hash(&copy, &hash.to_uppercase()).is_ok());
        assert_eq!(copy_has_hash(&copy, &digest(b"x").blake3_hex()).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
