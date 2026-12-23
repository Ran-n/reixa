/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.986488
+ Revised: 	2026/12/23 21:47:55.487718
*/

//! The installed-app record in the registry, as the updater reads and writes it: the user's own
//! entry for a per-user install, and the all-users entry the administrator's run brings up to date.

use std::path::PathBuf;

use reixa_desktop::{RecordFields, UninstallEntry};
use reixa_update::{InstallRecord, RecordValues, UNINSTALL_KEY};

/// The installer's uninstall entry for this user, or for all users.
pub struct WindowsRecord(UninstallEntry);

impl WindowsRecord {
    /// This user's entry, or in a debug build the `REIXA_UPDATE_RECORD` override's.
    pub fn per_user() -> Self {
        let key = reixa_update::overrides::value(reixa_update::overrides::RECORD_VAR);
        Self(UninstallEntry::new(key.as_deref().unwrap_or(UNINSTALL_KEY)))
    }

    pub fn all_users() -> Self {
        Self(UninstallEntry::all_users(UNINSTALL_KEY))
    }
}

impl InstallRecord for WindowsRecord {
    fn installed_folder(&self) -> Result<Option<PathBuf>, String> {
        self.0.install_location().map_err(|error| error.to_string())
    }

    fn version(&self) -> Result<Option<String>, String> {
        self.0.display_version().map_err(|error| error.to_string())
    }

    fn write(&self, values: &RecordValues) -> Result<(), String> {
        let fields = RecordFields {
            display_name: &values.display_name,
            version: &values.display_version,
            major: values.major,
            minor: values.minor,
        };
        self.0.write(&fields).map_err(|error| error.to_string())
    }
}
