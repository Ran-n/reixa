/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:47:54.846641
+ Revised: 	2026/12/23 21:47:54.846641
*/

//! Which language the interface speaks.

use reixa_ui_texts::Language;

/// The language of a saved code; an empty one follows Windows.
#[must_use]
pub fn of(code: &str) -> Language {
    if code.is_empty() {
        Language::from_locale(&sys_locale::get_locale().unwrap_or_default())
    } else {
        Language::from_locale(code)
    }
}
