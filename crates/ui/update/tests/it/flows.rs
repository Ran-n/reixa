/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.264778
+ Revised: 	2026/12/27 01:44:14.344923
*/

//! The flows against a local forge with a signed release: checks and their answers, the download
//! and the put-in-place, the quit and its restart, and the notes a run starts with.

use std::time::Duration;

use reixa_test_forge::Reply;
use reixa_ui_update::Restart;
use reixa_ui_update::rules::{CheckOrigin, Lock, Phase, Problem};
use reixa_update::InstallError;

use crate::support::{Options, Restart as Relaunch, Rig, Serve, WAIT};

mod notes;

fn check(rig: &Rig, origin: CheckOrigin) {
    rig.updater.check(origin);
    rig.updater.wait_for_work(WAIT);
}

fn offered(rig: &Rig) -> Option<String> {
    rig.updater.offer_version().map(|version| version.to_string())
}

#[test]
fn a_newer_release_is_offered() {
    let rig = Rig::serving(Serve::Newer);
    check(&rig, CheckOrigin::User);
    assert_eq!(offered(&rig).as_deref(), Some("1.1.0"));
    assert!(rig.forge.hits("/github") >= 1);
}

#[test]
fn the_same_version_is_up_to_date_and_nothing_is_offered() {
    let rig = Rig::serving(Serve::Same);
    check(&rig, CheckOrigin::User);
    assert_eq!(offered(&rig), None);
    assert!(rig.window_status().contains("is up to date"));
}

#[test]
fn a_release_without_its_program_file_is_out_but_has_no_build() {
    let rig = Rig::serving(Serve::NoBinary);
    check(&rig, CheckOrigin::User);
    assert_eq!(offered(&rig), None);
    assert!(rig.window_status().contains("has no build for this system yet"));
}

#[test]
fn one_forge_down_the_other_answers() {
    let rig = Rig::serving(Serve::OneForgeDown);
    check(&rig, CheckOrigin::User);
    assert_eq!(offered(&rig).as_deref(), Some("1.1.0"));
    assert_eq!(rig.updater.problem(), None);
}

#[test]
fn a_failed_check_never_removes_an_offer_already_known() {
    let rig = Rig::serving(Serve::Newer);
    check(&rig, CheckOrigin::User);
    rig.forge.route("/github", Reply::status(503));
    rig.forge.route("/gitlab", Reply::status(503));
    check(&rig, CheckOrigin::User);
    assert_eq!(offered(&rig).as_deref(), Some("1.1.0"));
    assert!(matches!(rig.updater.problem(), Some(Problem::CheckFailed(_))));
}

#[test]
fn an_automatic_failure_only_changes_the_settings_line() {
    let rig = Rig::serving(Serve::BothDown);
    check(&rig, CheckOrigin::Timer);
    assert_eq!(rig.updater.problem(), None, "the user didn't ask, so nothing is shown in the banner");
    assert!(rig.window_status().starts_with("Couldn't check for updates"));
}

#[test]
fn a_skipped_version_is_not_offered_until_stop_skipping() {
    let mut options = Options::serving(Serve::Newer);
    options.settings.skipped_version = Some("1.1.0".to_owned());
    let rig = Rig::with(options);
    check(&rig, CheckOrigin::User);
    assert_eq!(offered(&rig), None);
    rig.updater.stop_skipping();
    rig.updater.wait_for_work(WAIT);
    assert_eq!(offered(&rig).as_deref(), Some("1.1.0"));
    assert_eq!(rig.settings.get().skipped_version, None);
}

#[test]
fn newer_data_checks_at_once_even_when_skipped_and_automatic_checks_are_off() {
    let mut options = Options::serving(Serve::Newer);
    options.settings.skipped_version = Some("1.1.0".to_owned());
    options.settings.check_automatically = false;
    let rig = Rig::with(options);
    rig.updater.newer_data();
    rig.updater.wait_for_work(WAIT);
    assert_eq!(offered(&rig).as_deref(), Some("1.1.0"));
}

/// The updater as the app runs it, a moment after the start.
fn a_moment_later(options: Options, lock: Lock) -> Rig {
    let rig = Rig::with(Options { automatic: true, ..options });
    rig.updater.set_locked(lock);
    i_slint_backend_testing::mock_elapsed_time(reixa_update::FIRST_CHECK_DELAY + Duration::from_millis(100));
    rig.updater.wait_for_work(WAIT);
    rig
}

#[test]
fn every_start_checks_however_recent_the_last_check_was() {
    let mut options = Options::serving(Serve::Newer);
    options.settings.last_check = Some(1_800_000_000 - 5);
    assert_eq!(offered(&a_moment_later(options, Lock::Open)).as_deref(), Some("1.1.0"));
}

/// Automatic checks off and the newer version skipped.
fn quiet() -> Options {
    let mut options = Options::serving(Serve::Newer);
    options.settings.check_automatically = false;
    options.settings.skipped_version = Some("1.1.0".to_owned());
    options
}

#[test]
fn with_automatic_checks_off_an_open_app_asks_nobody() {
    let rig = a_moment_later(quiet(), Lock::Open);
    assert_eq!((offered(&rig), rig.forge.hits("/github")), (None, 0));
}

#[test]
fn a_locked_app_checks_all_the_same_and_offers_a_skipped_version() {
    assert_eq!(offered(&a_moment_later(quiet(), Lock::Locked)).as_deref(), Some("1.1.0"));
}

#[test]
fn the_window_tells_the_tray_of_an_offer() {
    let rig = Rig::serving(Serve::Newer);
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let t = std::rc::Rc::clone(&told);
    rig.window.on_news(move |news| t.borrow_mut().push(news.to_string()));
    check(&rig, CheckOrigin::User);
    slint::platform::update_timers_and_animations();
    rig.updater.dismiss();
    slint::platform::update_timers_and_animations();
    let told = told.borrow();
    assert!(told.len() == 2 && told[0].contains("1.1.0") && told[1].is_empty(), "{told:?}");
}

#[test]
fn a_build_from_source_asks_no_forge() {
    let mut options = Options::serving(Serve::Newer);
    options.build = reixa_update::Build::Source;
    let rig = Rig::with(options);
    check(&rig, CheckOrigin::User);
    assert_eq!(rig.forge.hits("/github"), 0);
    assert!(rig.window_status().contains("git pull"));
}

#[test]
fn an_update_puts_the_program_in_place_closes_the_window_and_the_quit_restarts_it() {
    let rig = Rig::serving(Serve::Newer);
    check(&rig, CheckOrigin::User);
    rig.updater.update_and_restart();
    rig.updater.wait_for_work(WAIT);
    assert!(matches!(rig.updater.phase(), Phase::Installed { .. }), "{:?}", rig.updater.phase());
    assert_eq!(rig.closes.get(), 1, "the window is asked to close once");
    assert_eq!(rig.replacer.replaced.lock().expect("the list").len(), 1);
    let finished = rig.updater.quit().finish(&[]);
    assert!(matches!(finished, reixa_ui_update::Restart::Started), "{finished:?}");
    assert_eq!(rig.replacer.restarts.lock().expect("the list").len(), 1);
    assert!(rig.settings.get().update_failed.is_none());
}

#[test]
fn a_refused_checksum_installs_nothing_and_says_so() {
    let rig = Rig::serving(Serve::WrongChecksum);
    check(&rig, CheckOrigin::User);
    rig.updater.update_and_restart();
    rig.updater.wait_for_work(WAIT);
    assert!(matches!(rig.updater.problem(), Some(Problem::Download { .. })), "{:?}", rig.updater.problem());
    assert_eq!(rig.updater.phase(), Phase::Idle);
    assert_eq!(rig.replacer.replaced.lock().expect("the list").len(), 0);
    assert_eq!(rig.closes.get(), 0);
    assert_eq!(rig.forge.hits("/dl/bin"), 0, "not one byte of the program was requested");
}

#[test]
fn a_no_to_the_administrator_prompt_leaves_the_app_open_and_says_so() {
    let mut options = Options::serving(Serve::Newer);
    options.refusal = Some(InstallError::NoPermission);
    let rig = Rig::with(options);
    check(&rig, CheckOrigin::User);
    rig.updater.update_and_restart();
    rig.updater.wait_for_work(WAIT);
    assert_eq!(rig.closes.get(), 0, "nothing asks the window to close");
    assert_eq!(rig.updater.phase(), Phase::Idle);
    let told = rig.updater.problem();
    assert!(matches!(told, Some(Problem::Replace { error: InstallError::NoPermission, .. })), "{told:?}");
    let finished = rig.updater.quit().finish(&[]);
    assert!(matches!(finished, Restart::NotNeeded), "{finished:?}");
}

#[test]
fn a_restart_that_fails_is_noted_for_the_next_start() {
    let mut options = Options::serving(Serve::Newer);
    options.restart = Relaunch::Refused;
    let rig = Rig::with(options);
    check(&rig, CheckOrigin::User);
    rig.updater.update_and_restart();
    rig.updater.wait_for_work(WAIT);
    let finished = rig.updater.quit().finish(&[]);
    assert!(matches!(finished, Restart::Failed(_)), "{finished:?}");
    assert_eq!(rig.settings.get().update_failed.as_deref(), Some("restart"));
    assert!(rig.replacer.reopened.lock().expect("the list").is_empty(), "the program itself couldn't start");
}

#[test]
fn a_setup_that_cannot_start_leaves_this_copy_open_again() {
    let mut options = Options::serving(Serve::Newer);
    options.restart = Relaunch::SetupRefused;
    let rig = Rig::with(options);
    check(&rig, CheckOrigin::User);
    rig.updater.update_and_restart();
    rig.updater.wait_for_work(WAIT);
    let hidden = ["--minimized".to_owned()];
    let finished = rig.updater.quit().finish(&hidden);
    assert!(matches!(finished, Restart::Failed(_)), "{finished:?}");
    assert!(rig.settings.get().update_failed.is_some(), "the next start says so");
    assert_eq!(*rig.replacer.reopened.lock().expect("the list"), [hidden.to_vec()]);
}

#[test]
fn quitting_with_nothing_running_needs_no_restart() {
    let rig = Rig::serving(Serve::Same);
    let finished = rig.updater.quit().finish(&[]);
    assert!(matches!(finished, Restart::NotNeeded), "{finished:?}");
}
