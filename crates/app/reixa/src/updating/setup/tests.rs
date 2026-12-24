/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:12:02.391718
+ Revised: 	2026/12/25 01:24:47.593811
*/

use reixa_update::signature::hashes::digest;

use super::*;

/// One user's own copy, whose setup never goes to an administrator.
fn own_copy(updates: &Path) -> RunSetup {
    RunSetup {
        elevate: |_, _| panic!("one user's copy asks for no administrator"),
        ..RunSetup::new(PathBuf::from(r"C:\app\reixa.exe"), InstalledFor::OneUser, updates.to_owned())
    }
}

/// The all-users copy, in a folder the user may write, whose administrator's run answers as `elevate`.
fn shared_copy(updates: &Path, elevate: ElevatedRun) -> RunSetup {
    let program = updates.join("app").join("reixa.exe");
    RunSetup { elevate, ..RunSetup::new(program, InstalledFor::AllUsers, updates.to_owned()) }
}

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
    let setup = own_copy(updates.path());
    setup.replace(&downloaded(updates.path(), b"setup")).expect("kept");
    let kept = updates.path().join("reixa-update-setup-1.2.0.exe");
    assert_eq!(std::fs::read(kept).expect("the kept setup"), b"setup");
}

#[test]
fn a_kept_setup_changed_since_is_never_started() {
    let updates = tempfile::tempdir().expect("a folder");
    let setup = own_copy(updates.path());
    setup.replace(&downloaded(updates.path(), b"setup")).expect("kept");
    std::fs::write(updates.path().join("reixa-update-setup-1.2.0.exe"), b"changed").expect("tampered");
    let error = setup.start_kept(Reopen::Window).expect_err("refused");
    assert!(error.to_string().contains("signed checksum"), "{error}");
    assert!(!updates.path().join(PENDING_NOTE).exists(), "no note for a setup that never ran");
}

#[test]
fn a_file_with_no_release_is_refused_and_nothing_is_kept() {
    let updates = tempfile::tempdir().expect("a folder");
    let setup = own_copy(updates.path());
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
    assert!(setup.start_kept(Reopen::Window).is_err(), "nothing kept");
}

#[test]
fn an_all_users_setup_starts_as_an_administrator_before_the_app_closes_and_only_once() {
    let updates = tempfile::tempdir().expect("a folder");
    std::fs::create_dir(updates.path().join("app")).expect("a folder the user may write");
    let setup = shared_copy(updates.path(), |program, arguments| {
        assert!(program.ends_with("reixa.exe") && arguments[0] == reixa_update::REPLACE_FLAG);
        assert!(arguments[1].ends_with("reixa-update-setup-1.2.0.exe"), "{arguments:?}");
        let note = Path::new(&arguments[1]).with_file_name(PENDING_NOTE);
        assert!(!note.exists(), "no note while Windows still asks: the answer may be no");
        Ok(0)
    });
    setup.replace(&downloaded(updates.path(), b"setup")).expect("started");
    let note = std::fs::read_to_string(updates.path().join(PENDING_NOTE)).expect("the note");
    let pending = PendingSetup::parse(&note).expect("readable");
    assert_eq!(pending.log, updates.path().join("app").join(ADMIN_LOG));
    let again = RunSetup { elevate: |_, _| panic!("asked twice"), ..setup };
    again.restart(Path::new(""), &[]).expect("nothing left to start");
}

#[test]
fn a_no_or_a_failed_administrators_run_starts_nothing_and_leaves_no_note() {
    let updates = tempfile::tempdir().expect("a folder");
    let declined =
        shared_copy(updates.path(), |_, _| Err(io::Error::from_raw_os_error(reixa_desktop::ERROR_CANCELLED)));
    let answer = declined.replace(&downloaded(updates.path(), b"setup"));
    assert_eq!(answer, Err(InstallError::NoPermission));
    assert!(!updates.path().join(PENDING_NOTE).exists());
    let failed = shared_copy(updates.path(), |_, _| Ok(1));
    let answer = failed.replace(&downloaded(updates.path(), b"setup"));
    assert!(matches!(answer, Err(InstallError::Administrator { .. })), "{answer:?}");
    assert!(!updates.path().join(PENDING_NOTE).exists());
}

#[cfg(windows)]
#[test]
fn a_second_update_asks_nobody_and_keeps_the_first_ones_note() {
    let updates = tempfile::tempdir().expect("a folder");
    let app = updates.path().join("app");
    std::fs::create_dir(&app).expect("the program's folder");
    std::fs::write(app.join(reixa_update::ADMIN_PID), std::process::id().to_string()).expect("a setup that runs");
    std::fs::write(updates.path().join(PENDING_NOTE), "the first one's").expect("its note");
    let setup = shared_copy(updates.path(), |_, _| panic!("asked"));
    let answer = setup.replace(&downloaded(updates.path(), b"setup"));
    let busy = Err(InstallError::Administrator {
        reason: Some(HelperReason::Busy),
        detail: "the installer of an earlier update is still running".to_owned(),
    });
    assert_eq!(answer, busy);
    let kept = std::fs::read_to_string(updates.path().join(PENDING_NOTE)).expect("still there");
    assert_eq!(kept, "the first one's");
}
