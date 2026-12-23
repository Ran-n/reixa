/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:47:56.999132
+ Revised: 	2026/12/23 21:47:56.999132
*/

//! The key page, the update bar and their parts of Settings, in both looks and languages.

use reixa::licence;
use reixa_ui_shared::{Licence, ReixaWindow, Update, UpdateBanner};
use reixa_ui_texts::Language;
use reixa_ui_texts::licence::{Day, Notice};
use slint::ComponentHandle as _;
use slint::platform::software_renderer::MinimalSoftwareWindow;

use super::{Picture, click, picture, settle};

/// Every notice in its longest language, with the page asking for a key and then for a check.
pub fn key_page(paper: &MinimalSoftwareWindow, window: &ReixaWindow, look: &str) -> Vec<Picture> {
    let locked = clavren_client::Outcome::NeedsActivation;
    let late = clavren_client::Outcome::NeedsCheck;
    let day = Day { year: 2026, month: 12, day: 23 };
    let mut seen = Vec::new();
    for (name, status, notice) in [
        ("ask", &locked, Notice::AskForKey),
        ("invalid", &locked, Notice::InvalidKey),
        ("in-use", &locked, Notice::InUseElsewhere),
        ("revoked", &locked, Notice::Revoked),
        ("ended", &late, Notice::Ended(Some(day))),
        ("withdrawn", &late, Notice::Withdrawn),
        ("offline", &late, Notice::NeedsInternet),
        ("wait", &locked, Notice::Wait { minutes: 2 }),
        ("unreachable", &locked, Notice::Unreachable),
        ("not-confirmed", &late, Notice::NotConfirmed),
        ("not-saved", &locked, Notice::NotSaved),
    ] {
        licence::draw(window, status, &Err(notice), Language::Galician);
        settle(paper);
        seen.push(picture(paper, &format!("key-{name}-{look}-gl")));
    }
    seen
}

/// The page can be left for Settings, so a copy without a licence can still be updated.
pub fn settings_without_a_licence(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Picture {
    assert!(!window.get_in_settings());
    window.set_in_settings(true);
    settle(paper);
    let seen = picture(paper, "key-settings-gl");
    click(paper, (40.0, 24.0));
    assert!(!window.get_in_settings(), "Back leads to the key page");
    seen
}

pub fn licensed(window: &ReixaWindow) {
    let until = chrono::DateTime::from_timestamp(4_000_000_000, 0).expect("a moment");
    let valid = clavren_client::Outcome::Licensed { licence_expires_at: None, offline_until: until, test: false };
    licence::draw(window, &valid, &Ok(valid.clone()), Language::Galician);
    assert!(window.global::<Licence>().get_licensed());
}

/// The bar over the window for an offer, a download and a long problem.
pub fn update_bar(paper: &MinimalSoftwareWindow, window: &ReixaWindow, look: &str) -> Vec<Picture> {
    let update = window.global::<Update>();
    let page = "https://github.com/Ran-n/reixa/releases/tag/v0.2.0";
    let problem = reixa_ui_texts::update::setup_not_started(Language::Galician, "0.2.0", page);
    let offer = reixa_ui_texts::update::offer(Language::Galician, "0.2.0");
    let loading = reixa_ui_texts::update::downloading(Language::Galician, "0.2.0", None);
    let mut seen = Vec::new();
    for (name, banner, text) in [
        ("offer", UpdateBanner::Offer, offer),
        ("download", UpdateBanner::Downloading, loading),
        ("problem", UpdateBanner::Problem, problem),
    ] {
        update.set_banner(banner);
        update.set_banner_text(text.into());
        settle(paper);
        seen.push(picture(paper, &format!("update-{name}-{look}-gl")));
    }
    update.set_banner(UpdateBanner::Hidden);
    seen
}
