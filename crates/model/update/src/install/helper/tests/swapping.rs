/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 09:24:06.844561
+ Revised: 	2026/12/24 23:19:09.829416
*/

//! The helper's success path, and what it does to the all-users record.

use reixa_desktop::sibling;

use super::super::*;
use super::world::{Fake, world};

#[test]
fn a_verified_download_replaces_the_program_and_leaves_the_old_one_aside() {
    let world = world(b"new version");
    world.sign_newer(b"new version");
    let outcome = world.run(&Fake::absent(), &world.trusted());
    assert_eq!(outcome, HelperExit::Done);
    assert_eq!(world.program_bytes(), b"new version");
    assert_eq!(std::fs::read(sibling(&world.program, ".old")).unwrap(), b"old version");
    assert_eq!(world.note_code(), None, "a success leaves no note");
    assert!(!world.program.with_file_name("reixa.exe.checked").exists());
}

#[test]
fn a_swap_changes_nothing_in_the_download_folder() {
    let world = world(b"new version");
    world.sign_newer(b"new version");
    let before = world.downloads();
    assert_eq!(world.run(&Fake::absent(), &world.trusted()), HelperExit::Done);
    assert_eq!(world.downloads(), before);
}

#[test]
fn an_all_users_record_for_this_folder_is_brought_to_the_version_the_signature_names() {
    let world = world(b"new version");
    world.sign_newer(b"new version");
    let folder = world.program.parent().unwrap().to_path_buf();
    let record = Fake::installed(&folder, "0.1.0");
    assert_eq!(world.run(&record, &world.trusted()), HelperExit::Done);
    assert_eq!(record.version.borrow().as_deref(), Some("0.2.0"));
    assert_eq!(record.writes.get(), 1);
}

#[test]
fn a_record_that_cannot_be_written_still_leaves_the_program_swapped_with_a_note() {
    let world = world(b"new version");
    world.sign_newer(b"new version");
    let folder = world.program.parent().unwrap().to_path_buf();
    let record = Fake { refuse_write: true, ..Fake::installed(&folder, "0.1.0") };
    assert_eq!(world.run(&record, &world.trusted()), HelperExit::Swapped);
    assert_eq!(world.program_bytes(), b"new version");
    assert_eq!(world.note_code().as_deref(), Some("record"));
}

#[test]
fn a_portable_copy_elsewhere_never_touches_the_record() {
    let world = world(b"new version");
    world.sign_newer(b"new version");
    let elsewhere = Fake::installed(Path::new(r"D:\tools"), "0.1.0");
    assert_eq!(world.run(&elsewhere, &world.trusted()), HelperExit::Done);
    assert_eq!(elsewhere.writes.get(), 0);
}
