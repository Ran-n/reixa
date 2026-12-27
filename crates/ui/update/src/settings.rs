/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:48:20.930787
+ Revised: 	2026/12/27 01:44:14.247822
*/

//! What the updater remembers between runs, in a file of its own beside the layouts: the updater runs on the
//! interface's thread, and the layouts belong to the keeper's.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use reixa_storage::Loaded;
use reixa_ui_texts::Language;
use serde::{Deserialize, Serialize};

const LOG: &str = "reixa::update";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub check_automatically: bool,
    /// Seconds since 1970 of the last check that got an answer. It plans nothing: every start checks.
    pub last_check: Option<i64>,
    pub skipped_version: Option<String>,
    /// The version that ran last, to say "Updated to …" once.
    pub last_run_version: Option<String>,
    /// A restart that failed, for the next start to say.
    pub update_failed: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            check_automatically: true,
            last_check: None,
            skipped_version: None,
            last_run_version: None,
            update_failed: None,
        }
    }
}

/// The updater's settings and the interface's language. Every clone is the same one.
#[derive(Clone)]
pub struct SharedSettings(Rc<Inner>);

struct Inner {
    file: PathBuf,
    settings: RefCell<Settings>,
    language: Cell<Language>,
}

impl SharedSettings {
    #[must_use]
    pub fn new(file: PathBuf, settings: Settings, language: Language) -> Self {
        Self(Rc::new(Inner { file, settings: RefCell::new(settings), language: Cell::new(language) }))
    }

    /// The saved settings; a file that can't be read is logged and the defaults count.
    #[must_use]
    pub fn load(file: PathBuf, language: Language) -> Self {
        let settings = match reixa_storage::load(&file) {
            Ok(Loaded::Found(settings)) => settings,
            Ok(Loaded::Missing) => Settings::default(),
            Ok(Loaded::Damaged(aside)) => {
                log::warn!(target: LOG, "the updater's settings were damaged; kept as {}", aside.display());
                Settings::default()
            }
            Err(error) => {
                log::error!(target: LOG, "the updater's settings can't be read: {error}");
                Settings::default()
            }
        };
        Self::new(file, settings, language)
    }

    #[must_use]
    pub fn get(&self) -> Settings {
        self.0.settings.borrow().clone()
    }

    pub fn read<T>(&self, part: impl FnOnce(&Settings) -> T) -> T {
        part(&self.0.settings.borrow())
    }

    /// Changes the settings and saves them; nothing is written when nothing changed.
    ///
    /// # Errors
    /// When the file can't be written; the change then counts until Reixa ends.
    pub fn change(&self, edit: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let before = self.get();
        edit(&mut self.0.settings.borrow_mut());
        let after = self.get();
        if after == before {
            return Ok(());
        }
        reixa_storage::save(&self.0.file, &after)
            .inspect_err(|error| log::error!(target: LOG, "the updater's settings can't be saved: {error}"))
    }

    #[must_use]
    pub fn language(&self) -> Language {
        self.0.language.get()
    }

    pub fn set_language(&self, language: Language) {
        self.0.language.set(language);
    }
}
