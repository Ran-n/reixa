/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:11:59.586883
+ Revised: 	2026/12/24 22:25:33.210095
*/

//! The helper's setup branch: a verified setup is copied beside the program, checked there, and
//! started with the installer's switches; every refusal removes its copy and starts nothing.

use std::path::PathBuf;

use reixa_desktop::sibling;

use super::super::*;
use super::world::{Fake, World, signature_text, world};
use crate::install::{PENDING_NOTE, PendingSetup, setup_log_name, staged_setup_name};
use crate::signature::SecretKey;
use crate::target::{Form, asset_name};

const SETUP_BYTES: &[u8] = b"setup bytes";

/// The name of the release's setup for `version`, as the signed statement names it.
fn setup_name(version: &str) -> String {
    asset_name(&Version::parse(version).unwrap(), Target::WindowsX86_64, Form::Setup)
}

/// Signs `bytes` as the setup of `version`, with the test key.
fn sign_setup(world: &World, bytes: &[u8], version: &str) {
    world.set_signature(signature_text(&world.key, bytes, version, &setup_name(version)));
}

/// Where the helper copies the setup for `version`: the program's own folder.
fn copy_of(world: &World, version: &str) -> PathBuf {
    let folder = world.program.parent().unwrap();
    folder.join(staged_setup_name(&Version::parse(version).unwrap()))
}

/// The pending note the app writes before the helper runs, for a setup of `version`.
fn pending_note(world: &World, version: &str) -> PathBuf {
    let note = PendingSetup {
        version: Version::parse(version).unwrap(),
        page: "https://example.invalid/v0.2.0".to_owned(),
        log: world.folder.join(setup_log_name(&Version::parse(version).unwrap())),
        pid: None,
    };
    let path = world.folder.join(PENDING_NOTE);
    std::fs::write(&path, note.to_text()).unwrap();
    path
}

fn assert_refused_without_running(world: &World, code: &str) {
    assert_eq!(world.note_code().as_deref(), Some(code));
    assert!(world.setup.launched.borrow().is_empty(), "nothing runs");
    assert!(!copy_of(world, "0.2.0").exists(), "no copy is left");
    assert_eq!(world.program_bytes(), b"old version");
}

#[test]
fn a_verified_setup_is_copied_beside_the_program_and_started_with_the_installer_switches() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    pending_note(&world, "0.2.0");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);

    let launched = world.setup.launched.borrow();
    assert_eq!(launched.len(), 1);
    let (program, arguments) = &launched[0];
    assert_eq!(program, &copy_of(&world, "0.2.0"));
    let app = world.program.parent().unwrap();
    assert!(arguments.starts_with(&[
        "/VERYSILENT".to_owned(),
        "/SUPPRESSMSGBOXES".to_owned(),
        "/NORESTART".to_owned(),
        "/ALLUSERS".to_owned()
    ]));
    assert!(arguments.contains(&format!("/DIR={}", app.display())), "{arguments:?}");
    assert!(
        arguments.contains(&format!("/LOG={}", world.folder.join(setup_log_name(&Version::new(0, 2, 0))).display()))
    );
    assert!(arguments.contains(&format!("/PENDING={}", world.folder.join(PENDING_NOTE).display())));
    assert!(arguments.contains(&"/WAITQUIT=60".to_owned()), "{arguments:?}");
    assert_eq!(world.program_bytes(), b"old version", "the running program is not replaced by a setup");
    assert_eq!(std::fs::read(program).unwrap(), SETUP_BYTES);
}

#[test]
fn the_note_gets_the_setup_process_id_and_keeps_its_page() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    let note = pending_note(&world, "0.2.0");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    let recorded = PendingSetup::parse(&std::fs::read_to_string(&note).unwrap()).unwrap();
    assert_eq!(recorded.pid, Some(4242));
    assert_eq!(recorded.page, "https://example.invalid/v0.2.0");
    assert_eq!(recorded.version, Version::new(0, 2, 0));
}

#[test]
fn a_setup_with_no_note_still_runs_and_writes_none() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    assert_eq!(world.setup.launched.borrow().len(), 1);
    assert!(!world.folder.join(PENDING_NOTE).exists());
}

#[test]
fn a_note_for_another_version_is_left_as_it_was_and_the_setup_still_runs() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    let note = pending_note(&world, "0.3.0");
    let before = std::fs::read_to_string(&note).unwrap();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    assert_eq!(std::fs::read_to_string(&note).unwrap(), before);
    assert_eq!(world.setup.launched.borrow().len(), 1);
}

#[test]
fn a_setup_changed_after_signing_is_refused_before_anything_runs() {
    let world = world(b"tampered bytes");
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_refused_without_running(&world, "checksum");
}

#[test]
fn a_setup_from_a_stranger_is_refused_unsigned() {
    let world = world(SETUP_BYTES);
    let stranger = SecretKey::generate().unwrap();
    world.set_signature(signature_text(&stranger, SETUP_BYTES, "0.2.0", &setup_name("0.2.0")));
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_refused_without_running(&world, "unsigned");
}

#[test]
fn a_setup_for_an_older_or_equal_version_is_refused() {
    for version in ["0.1.0", "0.0.9"] {
        let world = world(SETUP_BYTES);
        sign_setup(&world, SETUP_BYTES, version);
        assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed, "{version}");
        assert_eq!(world.note_code().as_deref(), Some("not-newer"), "{version}");
        assert!(world.setup.launched.borrow().is_empty(), "{version}");
    }
}

#[test]
fn a_setup_statement_naming_another_file_is_refused() {
    let world = world(SETUP_BYTES);
    let other = format!("{}-other", setup_name("0.2.0"));
    world.set_signature(signature_text(&world.key, SETUP_BYTES, "0.2.0", &other));
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("wrong-statement"));
    assert!(world.setup.launched.borrow().is_empty());
}

#[test]
fn a_setup_that_will_not_start_is_refused_and_leaves_no_copy() {
    let mut world = world(SETUP_BYTES);
    world.setup.fail = true;
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("setup"));
    assert_eq!(world.setup.launched.borrow().len(), 1, "the start was tried once");
    assert!(!copy_of(&world, "0.2.0").exists(), "no copy is left");
    assert!(!world.folder.join(PENDING_NOTE).exists(), "the app's note is not touched on a failed start");
    assert_eq!(world.program_bytes(), b"old version");
}

#[test]
fn a_setup_whose_copy_cannot_be_made_is_refused_as_setup() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    // A folder where the copy should go: the copy can't be created over it.
    std::fs::create_dir(copy_of(&world, "0.2.0")).unwrap();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.note_code().as_deref(), Some("setup"));
    assert!(world.setup.launched.borrow().is_empty());
    assert_eq!(world.program_bytes(), b"old version");
}

#[test]
fn a_portable_statement_never_starts_a_setup() {
    let world = world(SETUP_BYTES);
    world.sign_newer(SETUP_BYTES);
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    assert!(world.setup.launched.borrow().is_empty());
    assert_eq!(std::fs::read(sibling(&world.program, ".old")).unwrap(), b"old version");
}
