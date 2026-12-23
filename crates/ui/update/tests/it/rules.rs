/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.376075
+ Revised: 	2026/12/23 21:48:22.674352
*/

//! The pure rules: when a check or a download may start, what the banner shows, how long quitting
//! waits, and what a failed restart leaves for the next start.

use std::path::Path;
use std::time::Duration;

use reixa_ui_update::rules::{
    INSTALL_QUIT_WAIT, Notices, Phase, Problem, QUIT_WAIT, Shown, Slot, Stage, banner, cancel_applies, may_start_check,
    may_start_download, quit_wait, read_failure, stored_failure,
};
use reixa_update::{Build, Progress, Target};
use semver::Version;

const RELEASE: Build = Build::Release(Target::WindowsX86_64);

fn fetching(percent: u8) -> Phase {
    Phase::Downloading {
        version: Version::new(1, 1, 0),
        progress: Some(Progress::Percent(percent)),
        stage: Stage::Fetching,
    }
}

#[test]
fn a_check_waits_for_nothing_but_a_free_release_build_while_idle() {
    assert!(may_start_check(Slot::Free, RELEASE, &Phase::Idle));
    assert!(!may_start_check(Slot::Taken, RELEASE, &Phase::Idle), "a check is already running");
    assert!(!may_start_check(Slot::Free, RELEASE, &fetching(10)), "a download owns the updater");
    assert!(!may_start_check(Slot::Free, Build::Source, &Phase::Idle), "a build from source never checks");
}

#[test]
fn a_download_starts_only_when_idle_and_no_thread_is_still_stopping() {
    assert!(may_start_download(&Phase::Idle, Slot::Free));
    assert!(!may_start_download(&Phase::Idle, Slot::Taken), "a cancelled download is still stopping");
    assert!(!may_start_download(&fetching(0), Slot::Free));
}

#[test]
fn cancel_applies_only_while_the_bytes_are_fetched() {
    assert!(cancel_applies(&fetching(50)));
    let installing = Phase::Downloading { version: Version::new(1, 1, 0), progress: None, stage: Stage::Installing };
    assert!(!cancel_applies(&installing));
    assert!(!cancel_applies(&Phase::Idle));
}

#[test]
fn the_banner_shows_the_most_pressing_state() {
    let offer = Version::new(1, 1, 0);
    let updated = Version::new(1, 0, 0);
    let problem = Problem::RestartFailed;
    let installed = Phase::Installed { version: offer.clone(), page: "p".to_owned() };
    let none = Notices { problem: None, offer: None, old_copy: None, updated: None };
    assert_eq!(banner(&Phase::Idle, none), Shown::Hidden);
    let offered = Notices { offer: Some(&offer), updated: Some(&updated), ..none };
    assert_eq!(banner(&Phase::Idle, offered), Shown::Offer(offer.clone()));
    assert_eq!(banner(&Phase::Idle, Notices { updated: Some(&updated), ..none }), Shown::Updated(updated.clone()));
    let problem_first = Notices { problem: Some(&problem), offer: Some(&offer), ..none };
    assert_eq!(banner(&Phase::Idle, problem_first), Shown::Problem, "a problem is said before an offer");
    let installed_first = Notices { problem: Some(&problem), offer: Some(&offer), ..none };
    assert_eq!(banner(&installed, installed_first), Shown::Installed(offer.clone()));
    assert_eq!(banner(&fetching(42), none), Shown::Downloading(offer.clone(), Some(Progress::Percent(42))));
    let installing = Phase::Downloading { version: offer.clone(), progress: None, stage: Stage::Installing };
    assert_eq!(banner(&installing, Notices { offer: Some(&offer), ..none }), Shown::Installing(offer.clone()));
}

#[test]
fn the_old_copy_comes_after_an_offer_and_before_the_update_made_this_run() {
    let offer = Version::new(1, 1, 0);
    let updated = Version::new(1, 0, 0);
    let old = Path::new(r"C:\Program Files\Reixa");
    let only_old = Notices { problem: None, offer: None, old_copy: Some(old), updated: None };
    assert_eq!(banner(&Phase::Idle, only_old), Shown::OldCopy(old.to_owned()));
    let both = Notices { updated: Some(&updated), ..only_old };
    assert_eq!(banner(&Phase::Idle, both), Shown::OldCopy(old.to_owned()));
    let offer_first = Notices { offer: Some(&offer), ..only_old };
    assert_eq!(banner(&Phase::Idle, offer_first), Shown::Offer(offer.clone()));
    let problem_first = Notices { problem: Some(&Problem::RestartFailed), ..only_old };
    assert_eq!(banner(&Phase::Idle, problem_first), Shown::Problem);
}

#[test]
fn quitting_waits_five_seconds_for_a_download_and_a_minute_for_an_install() {
    assert_eq!(quit_wait(&fetching(1)), QUIT_WAIT);
    assert_eq!(quit_wait(&Phase::Idle), Duration::from_secs(5));
    let installing = Phase::Downloading { version: Version::new(1, 1, 0), progress: None, stage: Stage::Installing };
    assert_eq!(quit_wait(&installing), INSTALL_QUIT_WAIT);
}

#[test]
fn a_failed_restart_is_stored_as_a_code_and_read_back_as_its_problem() {
    assert_eq!(read_failure(&stored_failure(None)), Some(reixa_ui_update::rules::Problem::RestartFailed));
    let version = Version::new(1, 1, 0);
    let page = "https://example.invalid/v1.1.0";
    let stored = stored_failure(Some((&version, page)));
    assert_eq!(
        read_failure(&stored),
        Some(reixa_ui_update::rules::Problem::SetupNotStarted { version, page: page.to_owned() })
    );
}

#[test]
fn a_damaged_or_unknown_stored_code_gives_nothing() {
    assert_eq!(read_failure(""), None);
    assert_eq!(read_failure("restart now"), None);
    assert_eq!(read_failure("setup not-a-version https://example.invalid"), None);
    assert_eq!(read_failure("setup 1.1.0"), None, "a setup code needs its page");
}
