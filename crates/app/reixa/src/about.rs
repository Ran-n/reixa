/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 18:04:20.282274
+ Revised: 	2026/12/23 21:47:54.409812
*/

//! What the About section says that isn't a translated text.

use reixa_ui_shared::{About, LicenceView, ReixaWindow};
use slint::Global as _;

use crate::view::list;

const LICENCE: &str = include_str!("../../../../LICENSE");
/// Made by `cargo about` from `packaging/licences`; each ends in a line of `=`.
const OTHERS: &str = include_str!("../../../../packaging/licences/third-party.txt");
/// `cargo about` leaves Slint out, because its crates don't carry the text of the licence Reixa uses them under.
const SLINT: &str = include_str!("../../../../packaging/licences/slint.txt");

const SLINT_NAME: &str = "Slint Royalty-free License 2.0";

/// A licence of the libraries inside Reixa: its name, who uses it, its text.
pub fn others() -> Vec<(&'static str, &'static str, &'static str)> {
    let each = OTHERS.split("\n=====").map(str::trim).filter(|l| !l.is_empty());
    let each = each.map(|l| {
        let (name, rest) = l.split_once('\n').unwrap_or((l, ""));
        let (used_by, text) = rest.split_once('\n').unwrap_or((rest, ""));
        (name.trim(), used_by.trim(), text.trim())
    });
    [(SLINT_NAME, "Slint", SLINT.trim())].into_iter().chain(each).collect()
}

pub fn fill(window: &ReixaWindow) {
    let about = About::get(window);
    about.set_version(env!("CARGO_PKG_VERSION").into());
    about.set_released(reixa_update::build() != reixa_update::Build::Source);
    about.set_source(env!("CARGO_PKG_REPOSITORY").into());
    // its ruled lines are longer than the page is wide
    about.set_licence(LICENCE.trim().replace(&"─".repeat(77), &"─".repeat(40)).into());
    let views = others().into_iter().map(|(name, used_by, text)| LicenceView {
        name: name.into(),
        used_by: used_by.into(),
        text: text.into(),
    });
    about.set_others(list(views));
    follow_windows(window);
}

/// The logo moves unless animations are turned off in Windows.
pub fn follow_windows(window: &ReixaWindow) {
    About::get(window).set_moving(reixa_windows::animations_are_on());
}
