/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 09:24:07.061937
+ Revised: 	2026/12/24 22:25:33.135179
*/

use std::cell::RefCell;
use std::path::PathBuf;

use reixa_desktop::sibling;

use super::*;
use crate::install::HelperReason;
use crate::install::reason::Note;

/// A download on disk with its signature text, as the app holds one.
struct Staged {
    path: PathBuf,
    signature: String,
}

impl crate::install::Staged for Staged {
    fn path(&self) -> &Path {
        &self.path
    }

    fn blake3(&self) -> &str {
        "unused"
    }

    fn signature(&self) -> &str {
        &self.signature
    }
}

fn note(reason: Option<HelperReason>, detail: &str) -> Option<Note> {
    Some(Note { reason, detail: detail.to_owned() })
}

#[test]
fn a_writable_folder_is_replaced_directly() {
    assert_eq!(route(Ok(())).unwrap(), Route::Direct);
}

#[test]
fn access_denied_needs_the_administrator() {
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    assert_eq!(route(Err(denied)).unwrap(), Route::Elevated);
}

#[test]
fn only_an_all_users_copy_sends_its_setup_to_the_administrator() {
    let denied = || Err(io::Error::from(io::ErrorKind::PermissionDenied));
    assert_eq!(setup_route(denied(), InstalledFor::AllUsers).unwrap(), Route::Elevated);
    assert_eq!(setup_route(Ok(()), InstalledFor::AllUsers).unwrap(), Route::Direct);
    assert_eq!(setup_route(Ok(()), InstalledFor::OneUser).unwrap(), Route::Direct);
    let refused = setup_route(denied(), InstalledFor::OneUser).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn any_other_failure_is_reported_as_it_is() {
    for kind in [io::ErrorKind::StorageFull, io::ErrorKind::NotFound] {
        let error = route(Err(io::Error::from(kind))).unwrap_err();
        assert_eq!(error.kind(), kind);
    }
}

#[test]
fn the_helper_is_given_the_download_and_nothing_else() {
    let args = helper_arguments(Path::new(r"C:\dl\reixa-update-1"));
    assert_eq!(args, [REPLACE_FLAG, r"C:\dl\reixa-update-1"]);
}

#[test]
fn exit_codes_map_to_outcomes() {
    assert_eq!(elevated_outcome(Ok(0), None), Ok(()));
    assert_eq!(elevated_outcome(Ok(3), note(None, "record")), Ok(()));
    assert_eq!(
        elevated_outcome(Ok(1), note(Some(HelperReason::Checksum), "the copy didn't match")),
        Err(InstallError::Administrator {
            reason: Some(HelperReason::Checksum),
            detail: "the copy didn't match".to_owned()
        })
    );
}

#[test]
fn the_usage_errors_exit_code_is_never_read_as_a_swap() {
    assert_ne!(EXIT_SWAPPED, 2, "2 is the command line's usage error");
    assert!(elevated_outcome(Ok(2), None).is_err());
}

#[test]
fn exit_one_without_a_note_still_says_why_it_failed() {
    let Err(InstallError::Administrator { reason, detail }) = elevated_outcome(Ok(1), None) else {
        panic!("exit 1 is a failure")
    };
    assert_eq!(reason, None);
    assert!(detail.contains("without leaving its reason"), "{detail}");
}

#[test]
fn an_unknown_exit_code_is_a_failure_that_names_the_code() {
    let Err(InstallError::Administrator { reason, detail }) = elevated_outcome(Ok(7), None) else {
        panic!("unknown code is a failure")
    };
    assert_eq!(reason, None);
    assert!(detail.contains('7'), "{detail}");
}

#[test]
fn a_declined_prompt_is_no_permission() {
    let declined = io::Error::from_raw_os_error(reixa_desktop::ERROR_CANCELLED);
    assert_eq!(elevated_outcome(Err(declined), None), Err(InstallError::NoPermission));
}

#[test]
fn a_run_that_never_started_is_a_replace_failure() {
    let missing = io::Error::from(io::ErrorKind::NotFound);
    assert!(matches!(elevated_outcome(Err(missing), None), Err(InstallError::Replace(_))));
}

#[test]
fn the_signature_is_beside_the_download_during_the_run_and_gone_after() {
    let folder = tempfile::tempdir().unwrap();
    let download = folder.path().join("reixa-update-2");
    std::fs::write(&download, b"x").unwrap();
    let staged = Staged { path: download.clone(), signature: "the signature text".to_owned() };
    let seen = RefCell::new(None);
    let run = |program: &Path, args: &[String]| -> io::Result<u32> {
        assert_eq!(program, Path::new(r"C:\app\reixa.exe"));
        assert_eq!(args, helper_arguments(&download));
        *seen.borrow_mut() = std::fs::read_to_string(sibling(&download, ".minisig")).ok();
        std::fs::write(sibling(&download, ".reason"), "checksum\tthe copy didn't match").unwrap();
        Ok(1)
    };
    let result = run_elevated_replace(Path::new(r"C:\app\reixa.exe"), &staged, &run);
    assert_eq!(seen.borrow().as_deref(), Some("the signature text"));
    assert!(!sibling(&download, ".minisig").exists(), "the signature copy is removed");
    assert!(!sibling(&download, ".reason").exists(), "the note is read and removed");
    assert!(matches!(result, Err(InstallError::Administrator { reason: Some(HelperReason::Checksum), .. })));
}

#[test]
fn a_file_planted_at_the_signature_name_is_never_written_through() {
    let folder = tempfile::tempdir().unwrap();
    let outside = folder.path().join("elsewhere.txt");
    std::fs::write(&outside, b"keep").unwrap();
    let signature = folder.path().join("reixa-update-x.minisig");
    std::fs::hard_link(&outside, &signature).unwrap();
    write_fresh(&signature, b"signature").unwrap();
    assert_eq!(std::fs::read(&outside).unwrap(), b"keep");
    assert_eq!(std::fs::read(&signature).unwrap(), b"signature");
}
