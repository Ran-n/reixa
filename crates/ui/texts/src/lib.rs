/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:48:17.589976
+ Revised: 	2026/12/27 01:44:14.140585
*/

//! Every text the Rust side puts on screen, in each interface language. The Slint screens translate their own
//! words from `reixa-ui-shared`'s `.po` files; what Rust words is here, one `match` arm per language, so a
//! missing translation doesn't compile.

pub mod licence;
pub mod update;

/// An interface language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Galician,
}

impl Language {
    /// The language of a code or a Windows locale (`gl`, `gl-ES`); any other is English.
    #[must_use]
    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.split(['-', '_']).next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("gl") { Self::Galician } else { Self::English }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Galician => "gl",
        }
    }

    /// The name of its folder under `lang/`; the texts written in the screens themselves have none.
    #[must_use]
    pub const fn folder(self) -> &'static str {
        match self {
            Self::English => "",
            Self::Galician => "gl",
        }
    }
}

/// A file that can't be written, without the system's own words: those go to the log.
#[must_use]
pub const fn not_saved(language: Language) -> &'static str {
    match language {
        Language::English => {
            "Your last change couldn't be saved. Check that the disk has free space; Reixa will try again with the next change."
        }
        Language::Galician => {
            "Non se puido gardar o último cambio. Comproba que o disco ten espazo libre; Reixa volverao tentar co seguinte cambio."
        }
    }
}

/// Said in a message box, as there is no window to say it in; the reason is in the log.
#[must_use]
pub const fn not_started(language: Language) -> &'static str {
    match language {
        Language::English => {
            "Reixa couldn't start. Start it again; if it keeps failing, write to ran.hash@proton.me and attach the file reixa.log from %APPDATA%\\Breren\\reixa."
        }
        Language::Galician => {
            "Reixa non puido arrancar. Volve abrilo; se segue fallando, escribe a ran.hash@proton.me e achega o ficheiro reixa.log de %APPDATA%\\Breren\\reixa."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_region_of_galician_is_galician_and_anything_else_english() {
        for locale in ["gl", "gl-ES", "GL_es"] {
            assert_eq!(Language::from_locale(locale), Language::Galician, "{locale}");
        }
        for locale in ["", "en-GB", "pt-PT", "es", "glv"] {
            assert_eq!(Language::from_locale(locale), Language::English, "{locale}");
        }
    }
}
