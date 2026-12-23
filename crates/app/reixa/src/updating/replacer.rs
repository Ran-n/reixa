/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:20.067660
+ Revised: 	2026/12/23 21:47:55.534674
*/

//! The two ways a verified download goes in place for a portable copy: the running program's own
//! swap (elevated when its folder needs it, through the model's replacement), and, for tests only,
//! a plain copy onto a scratch file, never the test binary itself.

use std::io;
use std::path::{Path, PathBuf};

use reixa_desktop::{probe_beside, run_elevated, schedule_removal};
use reixa_update::{InstallError, Replacement, Replacer, Staged, replace_program_file};

/// The real swap: `program` is this process's own executable, read at start-up so the path is still
/// right after the swap has renamed the file.
pub struct SelfReplace {
    pub program: PathBuf,
}

impl Replacer for SelfReplace {
    fn replace(&self, file: &dyn Staged) -> Result<(), InstallError> {
        if self.program.as_os_str().is_empty() {
            return Err(InstallError::Replace("the program's own path is unknown".to_owned()));
        }
        let run = |program: &Path, arguments: &[String]| run_elevated(program, arguments);
        let schedule = |path: &Path| schedule_removal(path);
        let ports = Replacement { probe: probe_beside(&self.program), run: &run, schedule: &schedule };
        replace_program_file(&self.program, file, ports)
    }
}

/// Tests (debug builds only, through the replace override): a plain copy onto `target`.
pub struct MoveOnto {
    pub target: PathBuf,
}

impl Replacer for MoveOnto {
    fn replace(&self, file: &dyn Staged) -> Result<(), InstallError> {
        std::fs::copy(file.path(), &self.target)
            .map(drop)
            .map_err(|error: io::Error| InstallError::Replace(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use reixa_update::signature::hashes::digest;

    use super::*;

    /// A verified file for the test: its path and the hash the statement signed.
    struct Staging {
        path: PathBuf,
        blake3: String,
    }

    impl Staged for Staging {
        fn path(&self) -> &Path {
            &self.path
        }

        fn blake3(&self) -> &str {
            &self.blake3
        }

        fn signature(&self) -> &str {
            "not checked here"
        }
    }

    /// A scratch folder with a program and a download holding `bytes`.
    fn scratch(bytes: &[u8], blake3: &str) -> (tempfile::TempDir, PathBuf, Staging) {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let program = folder.path().join("reixa.exe");
        let download = folder.path().join("reixa-update-download");
        std::fs::write(&program, b"old version").expect("the old program");
        std::fs::write(&download, bytes).expect("the download");
        (folder, program, Staging { path: download, blake3: blake3.to_owned() })
    }

    #[test]
    fn the_scratch_copy_replaces_only_its_target() {
        let hash = digest(b"new version").blake3_hex();
        let (folder, program, staged) = scratch(b"new version", &hash);
        let target = folder.path().join("target.exe");
        MoveOnto { target: target.clone() }.replace(&staged).expect("the copy");
        assert_eq!(std::fs::read(&target).expect("the target"), b"new version");
        assert_eq!(std::fs::read(&program).expect("the program"), b"old version");
    }

    #[test]
    fn an_unknown_program_path_refuses_the_update() {
        let hash = digest(b"new version").blake3_hex();
        let (_folder, _program, staged) = scratch(b"new version", &hash);
        let refused = SelfReplace { program: PathBuf::new() }.replace(&staged).expect_err("refused");
        assert!(refused.to_string().contains("own path is unknown"), "{refused}");
    }
}
