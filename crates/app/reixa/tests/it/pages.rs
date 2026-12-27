/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:47:56.999132
+ Revised: 	2026/12/27 01:44:14.060162
*/

//! The key page, the update bar and their parts of Settings, in both looks and languages.

use std::cell::Cell;
use std::rc::Rc;

use reixa::licence;
use reixa_ui_shared::{Languages, Licence, ReixaWindow, Update, UpdateBanner};
use reixa_ui_texts::Language;
use reixa_ui_texts::licence::{Day, Notice};
use slint::ComponentHandle as _;
use slint::platform::Key;
use slint::platform::software_renderer::MinimalSoftwareWindow;

use super::editing::press;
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

/// Without a licence the language is the only setting, in the corner, and updates can still be looked for.
pub fn the_corner_of_the_key_page(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Vec<Picture> {
    let update = window.global::<Update>();
    update.set_status_line(reixa_ui_texts::update::status_line(Language::Galician, None, "").into());
    let mut seen = Vec::new();
    settle(paper);
    let before = picture(paper, "key-corner-gl");
    // Settings can't be reached, not even from the tray
    window.set_in_settings(true);
    settle(paper);
    assert!(picture(paper, "key-corner-gl") == before);
    window.set_in_settings(false);
    let picked = Rc::new(Cell::new(None));
    let p = Rc::clone(&picked);
    let languages = window.global::<Languages>();
    languages.on_choose(move |i| p.set(Some(i)));
    languages.set_current(1);
    for (look, scheme) in [("light", 1), ("dark", 2)] {
        window.set_theme(scheme);
        settle(paper);
        click(paper, (1110.0, 24.0));
        settle(paper);
        seen.push(picture(paper, &format!("languages-{look}")));
        click(paper, (1000.0, 65.0));
        assert_eq!(picked.take(), Some(0), "English");
        click(paper, (1110.0, 24.0));
        press(paper, Key::Escape);
        press(paper, Key::Return);
        assert_eq!(picked.take(), None, "Escape closes the list");
        settle(paper);
    }
    let asked = Rc::new(Cell::new(0));
    let a = Rc::clone(&asked);
    update.on_check_now(move || a.set(a.get() + 1));
    click(paper, (570.0, 466.0));
    assert_eq!(asked.get(), 1, "updates can be looked for");
    seen
}

/// The same control in Settings: the flag, the name and an arrow; the keyboard works it too.
pub fn languages_in_settings(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Vec<Picture> {
    let picked = Rc::new(Cell::new(None));
    let p = Rc::clone(&picked);
    let languages = window.global::<Languages>();
    languages.on_choose(move |i| p.set(Some(i)));
    languages.set_current(0);
    window.set_in_settings(true);
    let mut seen = Vec::new();
    for (look, scheme) in [("light", 1), ("dark", 2)] {
        window.set_theme(scheme);
        settle(paper);
        click(paper, (690.0, 240.0));
        press(paper, Key::DownArrow);
        settle(paper);
        seen.push(picture(paper, &format!("settings-languages-{look}")));
        press(paper, Key::Return);
        assert_eq!(picked.take(), Some(1), "Galego");
        settle(paper);
    }
    window.set_in_settings(false);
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
