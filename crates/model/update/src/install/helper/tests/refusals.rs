/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 09:24:06.959917
+ Revised: 	2026/12/24 23:19:09.669861
*/

//! Every way the helper refuses: nothing is replaced, and a note in the program's folder says why.

use reixa_desktop::sibling;

use super::super::*;
use super::world::{Fake, portable, signature_text, world};
use crate::signature::SecretKey;
use crate::signature::hashes::digest;
use crate::signature::minisign::sign;

#[test]
fn a_download_outside_the_update_folder_is_refused_and_nothing_is_written_beside_it() {
    let world = world(b"new version");
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = elsewhere.path().join("reixa-update-9");
    std::fs::write(&outside, b"new version").unwrap();
    world.sign_newer(b"new version");
    std::fs::copy(sibling(&world.download, ".minisig"), sibling(&outside, ".minisig")).unwrap();
    assert_eq!(world.run_on(&outside, &Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.program_bytes(), b"old version");
    assert_eq!(world.note_code().as_deref(), Some("refused"));
    assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 2, "the download and its signature");
}

#[test]
fn a_file_without_the_download_prefix_is_refused() {
    let world = world(b"new version");
    let evil = world.folder.join("evil.exe");
    std::fs::write(&evil, b"new version").unwrap();
    world.sign_newer(b"new version");
    std::fs::copy(sibling(&world.download, ".minisig"), sibling(&evil, ".minisig")).unwrap();
    assert_eq!(world.run_on(&evil, &Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.program_bytes(), b"old version");
    assert_eq!(world.note_code().as_deref(), Some("refused"));
}

#[test]
fn a_signature_from_a_stranger_is_refused_with_a_note() {
    let world = world(b"new version");
    let stranger = SecretKey::generate().unwrap();
    world.set_signature(signature_text(&stranger, b"new version", "0.2.0", &portable("0.2.0")));
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("unsigned"));
    assert_eq!(world.program_bytes(), b"old version");
}

#[test]
fn a_key_outside_the_trusted_list_is_not_trusted_even_if_it_signed() {
    let world = world(b"new version");
    world.sign_newer(b"new version");
    let other = SecretKey::generate().unwrap().public();
    assert_eq!(world.run(&Fake::absent(), &[other]), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("unsigned"));
}

#[test]
fn a_missing_signature_is_refused() {
    let world = world(b"new version");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("unsigned"));
}

#[test]
fn a_statement_that_is_not_a_release_statement_is_refused() {
    let world = world(b"new version");
    let comment = "something else entirely";
    let text = sign(&world.key, &digest(b"new version").blake2b, comment).unwrap();
    std::fs::write(sibling(&world.download, ".minisig"), text).unwrap();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("wrong-statement"));
}

#[test]
fn another_target_of_the_release_is_refused() {
    let world = world(b"new version");
    let other = format!("{}-other", portable("0.2.0"));
    world.set_signature(signature_text(&world.key, b"new version", "0.2.0", &other));
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("wrong-statement"));
    assert!(world.setup.launched.borrow().is_empty());
}

#[test]
fn an_older_or_equal_version_is_refused_as_a_downgrade() {
    for version in ["0.1.0", "0.0.9"] {
        let world = world(b"new version");
        world.set_signature(signature_text(&world.key, b"new version", version, &portable(version)));
        assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed, "{version}");
        assert_eq!(world.note_code().as_deref(), Some("not-newer"), "{version}");
        assert_eq!(world.program_bytes(), b"old version");
    }
}

#[test]
fn a_download_that_is_not_the_signed_bytes_is_refused_and_nothing_is_replaced() {
    let world = world(b"tampered bytes");
    world.set_signature(signature_text(&world.key, b"new version", "0.2.0", &portable("0.2.0")));
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("checksum"));
    assert_eq!(world.program_bytes(), b"old version");
    assert!(!world.program.with_file_name("reixa.exe.new").exists());
    assert!(!world.program.with_file_name("reixa.exe.old").exists());
    assert!(!world.program.with_file_name("reixa.exe.checked").exists());
}

#[test]
fn the_last_runs_note_is_never_read_as_this_ones() {
    let world = world(b"new version");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("unsigned"));
    world.sign_newer(b"new version");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    assert_eq!(world.note_code(), None);
}
