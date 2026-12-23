/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:40:45.706646
+ Revised: 	2026/12/23 21:48:22.795613
*/

//! The old all-users copy beside a per-user copy: its banner, the elevated uninstaller that removes
//! it, the answers that leave it in place, and × hiding it until the next start.

use std::path::PathBuf;

use reixa_ui_shared::{Update, UpdateBanner};
use reixa_ui_update::OldCopy;
use reixa_ui_update::rules::CheckOrigin;
use slint::ComponentHandle;

use crate::support::{Options, Rig, Serve, Uninstall, WAIT};

const LOCATION: &str = "C:/Program Files/Reixa";
const UNINSTALLER: &str = "C:/Program Files/Reixa/unins000.exe";
const SILENT: [&str; 3] = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];

fn old_copy() -> OldCopy {
    OldCopy { location: PathBuf::from(LOCATION), uninstaller: PathBuf::from(UNINSTALLER) }
}

fn with_old_copy(uninstall: Uninstall) -> Options {
    let mut options = Options::serving(Serve::Same);
    options.old_copy = Some(old_copy());
    options.uninstall = uninstall;
    options
}

#[test]
fn an_old_all_users_copy_is_offered_removal_and_the_banner_says_where_it_is() {
    let rig = Rig::with(with_old_copy(Uninstall::Removed));
    let update = rig.window.global::<Update>();
    assert_eq!(update.get_banner(), UpdateBanner::OldCopy);
    assert!(update.get_banner_text().to_string().contains(LOCATION), "{}", update.get_banner_text());
}

#[test]
fn without_an_old_copy_no_such_banner_is_shown() {
    let rig = Rig::serving(Serve::Same);
    assert_ne!(rig.window.global::<Update>().get_banner(), UpdateBanner::OldCopy);
}

#[test]
fn remove_runs_the_uninstaller_elevated_and_silently_and_the_banner_clears() {
    let options = with_old_copy(Uninstall::Removed);
    let calls = options.elevated.clone();
    let rig = Rig::with(options);
    let update = rig.window.global::<Update>();
    update.invoke_remove_old_copy();
    rig.updater.wait_for_work(WAIT);
    let recorded = calls.lock().expect("the calls").clone();
    let arguments: Vec<String> = SILENT.iter().map(|argument| (*argument).to_owned()).collect();
    assert_eq!(recorded, vec![(PathBuf::from(UNINSTALLER), arguments)]);
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
}

#[test]
fn a_declined_prompt_says_the_copy_is_still_there_and_how_to_remove_it() {
    let rig = Rig::with(with_old_copy(Uninstall::Declined));
    let update = rig.window.global::<Update>();
    update.invoke_remove_old_copy();
    rig.updater.wait_for_work(WAIT);
    assert_eq!(update.get_banner(), UpdateBanner::Problem);
    assert_eq!(
        update.get_banner_text().to_string(),
        "The old copy couldn't be removed: administrator permission wasn't given. \
         Remove “reixa” in Windows Settings › Apps instead."
    );
}

#[test]
fn an_uninstaller_that_fails_says_so_and_keeps_the_copy_offered() {
    let rig = Rig::with(with_old_copy(Uninstall::Failed));
    let update = rig.window.global::<Update>();
    update.invoke_remove_old_copy();
    rig.updater.wait_for_work(WAIT);
    assert_eq!(update.get_banner(), UpdateBanner::Problem);
    assert!(update.get_banner_text().to_string().contains("its uninstaller stopped"));
}

#[test]
fn the_x_hides_the_old_copy_for_this_run_only() {
    let rig = Rig::with(with_old_copy(Uninstall::Removed));
    let update = rig.window.global::<Update>();
    update.invoke_dismiss_old_copy();
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
}

#[test]
fn an_offered_update_is_said_before_the_old_copy() {
    let mut options = Options::serving(Serve::Newer);
    options.old_copy = Some(old_copy());
    let rig = Rig::with(options);
    rig.updater.check(CheckOrigin::User);
    rig.updater.wait_for_work(WAIT);
    assert_eq!(rig.window.global::<Update>().get_banner(), UpdateBanner::Offer);
}
