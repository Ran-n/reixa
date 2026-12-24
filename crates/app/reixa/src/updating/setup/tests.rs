/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:12:02.391718
+ Revised: 	2026/12/24 22:25:33.017421
*/

use reixa_update::signature::hashes::digest;

use super::*;

const WINDOWS_PATH: &str = r"C:\app\reixa.exe";

struct Downloaded {
    path: PathBuf,
    blake3: String,
    version: Version,
}

impl Staged for Downloaded {
    fn path(&self) -> &Path {
        &self.path
    }

    fn blake3(&self) -> &str {
        &self.blake3
    }

    fn signature(&self) -> &str {
        ""
    }

    fn release(&self) -> Option<(&Version, &str)> {
        Some((&self.version, "https://example.invalid/v1.2.0"))
    }
}

fn downloaded(folder: &Path, bytes: &[u8]) -> Downloaded {
    let path = folder.join("reixa-update-download");
    std::fs::write(&path, bytes).expect("the download");
    Downloaded { path, blake3: digest(bytes).blake3_hex(), version: Version::new(1, 2, 0) }
}

#[test]
fn the_verified_setup_is_kept_under_its_download_name() {
    let updates = tempfile::tempdir().expect("a folder");
    let setup = RunSetup::new(PathBuf::from(r"C:\app"), InstalledFor::OneUser, updates.path().to_owned());
    setup.replace(&downloaded(updates.path(), b"setup")).expect("kept");
    let kept = updates.path().join("reixa-update-setup-1.2.0.exe");
    assert_eq!(std::fs::read(kept).expect("the kept setup"), b"setup");
}

#[test]
fn a_kept_setup_changed_since_is_never_started() {
    let updates = tempfile::tempdir().expect("a folder");
    let setup = RunSetup::new(PathBuf::from(r"C:\app"), InstalledFor::OneUser, updates.path().to_owned());
    setup.replace(&downloaded(updates.path(), b"setup")).expect("kept");
    std::fs::write(updates.path().join("reixa-update-setup-1.2.0.exe"), b"changed").expect("tampered");
    let error = setup.start(Reopen::Window, Path::new(WINDOWS_PATH)).expect_err("refused");
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(!updates.path().join(PENDING_NOTE).exists(), "no note for a setup that never ran");
}

#[test]
fn a_file_with_no_release_is_refused_and_nothing_is_kept() {
    let updates = tempfile::tempdir().expect("a folder");
    let setup = RunSetup::new(PathBuf::from(r"C:\app"), InstalledFor::OneUser, updates.path().to_owned());
    let bare = Downloaded { path: updates.path().join("x"), blake3: String::new(), version: Version::new(0, 0, 0) };
    struct Bare<'a>(&'a Downloaded);
    impl Staged for Bare<'_> {
        fn path(&self) -> &Path {
            self.0.path()
        }
        fn blake3(&self) -> &str {
            ""
        }
        fn signature(&self) -> &str {
            ""
        }
    }
    assert!(matches!(setup.replace(&Bare(&bare)), Err(InstallError::Replace(_))));
    assert!(setup.start(Reopen::Window, Path::new(WINDOWS_PATH)).is_err(), "nothing kept");
}
