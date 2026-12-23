/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.351264
+ Revised: 	2026/12/23 21:48:18.841180
*/

//! The two helpers every updater sentence uses: pick the language's words, and fill the `{name}`
//! places in them.

use crate::Language;

/// Picks the sentence for the language.
pub fn pick(language: Language, english: &'static str, galician: &'static str) -> &'static str {
    match language {
        Language::English => english,
        Language::Galician => galician,
    }
}

/// `template` with each `{name}` replaced by its value.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(template.to_owned(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
}
