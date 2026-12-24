/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:11:59.586883
+ Revised: 	2026/12/24 23:35:34.534168
*/

//! The helper's setup branch: a verified setup's bytes are written beside the program and started with
//! the installer's switches; every refusal leaves no copy and starts nothing. Nothing changes in the
//! user's download folder, whatever happens.

use std::path::PathBuf;

use reixa_desktop::sibling;

use super::super::*;
use super::world::{Fake, World, signature_text, world};
use crate::install::{ADMIN_LOG, ADMIN_PID, PENDING_NOTE, staged_setup_name};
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

fn assert_refused_without_running(world: &World, code: &str) {
    assert_eq!(world.note_code().as_deref(), Some(code));
    assert!(world.setup.launched.borrow().is_empty(), "nothing runs");
    assert!(!copy_of(world, "0.2.0").exists(), "no copy is left");
    assert_eq!(world.program_bytes(), b"old version");
}

#[test]
fn a_verified_setup_is_written_beside_the_program_and_started_with_the_installer_switches() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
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
    assert!(arguments.contains(&format!("/LOG={}", app.join(ADMIN_LOG).display())), "{arguments:?}");
    assert!(arguments.contains(&format!("/PENDING={}", app.join(ADMIN_PID).display())), "{arguments:?}");
    assert!(!arguments.iter().any(|argument| argument.contains("updates")), "the user's folder: {arguments:?}");
    assert!(arguments.contains(&"/WAITQUIT=60".to_owned()), "{arguments:?}");
    assert_eq!(world.program_bytes(), b"old version", "the running program is not replaced by a setup");
    assert_eq!(std::fs::read(program).unwrap(), SETUP_BYTES);
}

#[test]
fn the_setups_process_id_is_kept_beside_the_program_and_the_download_folder_stays_as_it_was() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    std::fs::write(world.folder.join(PENDING_NOTE), "the app's own note").unwrap();
    let before = world.downloads();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    let app = world.program.parent().unwrap();
    assert_eq!(std::fs::read_to_string(app.join(ADMIN_PID)).unwrap(), "4242");
    assert_eq!(world.downloads(), before);
}

#[test]
fn a_refusal_changes_nothing_in_the_download_folder() {
    let world = world(b"tampered bytes");
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    let before = world.downloads();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_eq!(world.downloads(), before);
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
    assert!(!world.program.with_file_name(ADMIN_PID).exists(), "no process to note");
    assert_eq!(world.program_bytes(), b"old version");
}

#[test]
fn a_setup_whose_copy_cannot_be_written_is_refused_as_setup() {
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

#[test]
fn the_setup_gets_an_empty_temporary_folder_beside_the_program() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    let temp = world.program.with_file_name("reixa-update-temp");
    std::fs::create_dir_all(temp.join("is-LEFT.tmp")).unwrap();
    std::fs::write(temp.join("is-LEFT.tmp").join("setup.tmp"), b"left from before").unwrap();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    assert_eq!(*world.setup.temp.borrow(), Some((temp, true)));
}

#[test]
fn without_a_temporary_folder_of_its_own_no_setup_starts() {
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    std::fs::write(world.program.with_file_name("reixa-update-temp"), b"in the way").unwrap();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_refused_without_running(&world, "setup");
}

/// Windows only: elsewhere a running program can be written to, and there are no setups.
#[cfg(windows)]
#[test]
fn a_second_update_is_refused_while_a_setup_runs_and_its_files_stay() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let world = world(SETUP_BYTES);
    sign_setup(&world, SETUP_BYTES, "0.2.0");
    let earlier = copy_of(&world, "0.1.5");
    std::fs::write(&earlier, b"an earlier setup").unwrap();
    std::fs::write(world.program.with_file_name(ADMIN_PID), "77").unwrap();
    let unpacked = world.program.with_file_name("reixa-update-temp").join("setup.tmp");
    std::fs::create_dir(unpacked.parent().unwrap()).unwrap();
    std::fs::write(&unpacked, b"its second stage").unwrap();
    // Held as Windows holds a running program: others may read it, not write to it.
    let running = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&earlier).unwrap();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Failed);
    assert_refused_without_running(&world, "busy");
    assert!(unpacked.exists() && earlier.exists());
    assert_eq!(std::fs::read_to_string(world.program.with_file_name(ADMIN_PID)).unwrap(), "77");
    drop(running);
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done, "once it has ended");
}
