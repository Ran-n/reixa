/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.541453
+ Revised: 	2026/12/23 21:48:24.094542
*/

//! The banner and Settings › Updates on a headless window: what each state shows, and the Slint
//! callbacks wired to the updater (Skip, Dismiss, Stop skipping, Check now, the switch).

use reixa_ui_shared::{Update, UpdateBanner};
use reixa_ui_update::rules::CheckOrigin;
use reixa_update::Build;
use slint::ComponentHandle;

use crate::support::{Options, Rig, Serve, WAIT};

fn check(rig: &Rig, origin: CheckOrigin) {
    rig.updater.check(origin);
    rig.updater.wait_for_work(WAIT);
}

#[test]
fn a_newer_release_shows_the_offer_and_its_settings_line() {
    let rig = Rig::serving(Serve::Newer);
    check(&rig, CheckOrigin::User);
    let update = rig.window.global::<Update>();
    assert_eq!(update.get_banner(), UpdateBanner::Offer);
    assert_eq!(update.get_banner_text().to_string(), "Reixa 1.1.0 is available.");
    assert!(update.get_available());
    assert_eq!(update.get_status_line().to_string(), "Reixa 1.1.0 is available (checked 08:00).");
}

#[test]
fn nothing_shows_before_a_check_and_the_version_line_names_the_build() {
    let rig = Rig::serving(Serve::Newer);
    let update = rig.window.global::<Update>();
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
    assert_eq!(update.get_status_line().to_string(), "Not checked for updates yet.");
    assert_eq!(update.get_version_line().to_string(), "Version 1.0.0 · release build for windows-x86_64");
    assert!(!update.get_source_build());
}

#[test]
fn a_source_build_shows_no_controls_and_asks_nobody() {
    let mut options = Options::serving(Serve::Newer);
    options.build = Build::Source;
    let rig = Rig::with(options);
    check(&rig, CheckOrigin::User);
    let update = rig.window.global::<Update>();
    assert!(update.get_source_build());
    assert_eq!(update.get_version_line().to_string(), "Version 1.0.0 · built from source");
    assert!(update.get_status_line().to_string().contains("git pull"));
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
    assert_eq!(rig.forge.hits("/github"), 0, "a build from source never asks a forge");
}

#[test]
fn a_user_check_that_fails_shows_the_problem_until_its_close() {
    let rig = Rig::serving(Serve::BothDown);
    check(&rig, CheckOrigin::User);
    let update = rig.window.global::<Update>();
    assert_eq!(update.get_banner(), UpdateBanner::Problem);
    assert_eq!(
        update.get_banner_text().to_string(),
        "Couldn't check for updates: GitHub: the server answered 503; GitLab: the server answered 404."
    );
    update.invoke_dismiss_problem();
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
}

#[test]
fn skip_hides_the_offer_and_stop_skipping_offers_it_again() {
    let rig = Rig::serving(Serve::Newer);
    check(&rig, CheckOrigin::User);
    let update = rig.window.global::<Update>();
    update.invoke_skip();
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
    assert_eq!(update.get_skipped().to_string(), "1.1.0");
    assert!(update.get_status_line().to_string().contains("you chose to skip it"));
    update.invoke_stop_skipping();
    rig.updater.wait_for_work(WAIT);
    assert_eq!(update.get_banner(), UpdateBanner::Offer);
    assert_eq!(update.get_skipped().to_string(), "");
}

#[test]
fn dismissing_the_offer_hides_it_but_keeps_the_offer() {
    let rig = Rig::serving(Serve::Newer);
    check(&rig, CheckOrigin::User);
    let update = rig.window.global::<Update>();
    update.invoke_dismiss();
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
    assert!(update.get_available(), "the Settings line still offers it");
    assert_eq!(rig.updater.offer_version().map(|version| version.to_string()).as_deref(), Some("1.1.0"));
}

#[test]
fn the_switch_is_saved_and_shown() {
    let rig = Rig::serving(Serve::Same);
    let update = rig.window.global::<Update>();
    assert!(update.get_automatic());
    update.invoke_set_automatic(false);
    assert!(!update.get_automatic());
    assert!(!rig.settings.get().check_automatically);
}

#[test]
fn the_check_now_button_checks_and_shows_up_to_date() {
    let rig = Rig::serving(Serve::Same);
    let update = rig.window.global::<Update>();
    update.invoke_check_now();
    rig.updater.wait_for_work(WAIT);
    assert!(update.get_status_line().to_string().starts_with("Reixa is up to date (checked 08:00)"));
    assert_eq!(update.get_banner(), UpdateBanner::Hidden);
}
