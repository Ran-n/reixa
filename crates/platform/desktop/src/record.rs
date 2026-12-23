/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:27.041526
+ Revised: 	2026/12/23 21:48:09.445102
*/

//! The installer's entry under `…\Uninstall`, in `HKEY_CURRENT_USER` for a per-user install or
//! `HKEY_LOCAL_MACHINE` for an all-users one. Other systems have no such record.

use std::path::PathBuf;

/// Which registry hive an installer's entry lives in: per-user installs use `HKEY_CURRENT_USER`,
/// all-users installs `HKEY_LOCAL_MACHINE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    CurrentUser,
    AllUsers,
}

/// One uninstall entry, by its key path under the hive.
pub struct UninstallEntry {
    #[cfg_attr(not(windows), expect(dead_code, reason = "only Windows has an installed-app record"))]
    key: String,
    #[cfg_attr(not(windows), expect(dead_code, reason = "only Windows has an installed-app record"))]
    hive: Hive,
}

/// What an update writes into the record.
#[derive(Debug, Clone, Copy)]
pub struct RecordFields<'a> {
    pub display_name: &'a str,
    pub version: &'a str,
    pub major: u32,
    pub minor: u32,
}

impl UninstallEntry {
    /// The entry at `key`, a path under `HKEY_CURRENT_USER` (for example
    /// `Software\Microsoft\Windows\CurrentVersion\Uninstall\<app>`). Creating it is not done here:
    /// the installer writes it, and [`UninstallEntry::write`] only updates an existing one.
    pub fn new(key: &str) -> Self {
        Self { key: key.to_owned(), hive: Hive::CurrentUser }
    }

    /// The entry at `key` under `HKEY_LOCAL_MACHINE`, where an all-users install records itself.
    pub fn all_users(key: &str) -> Self {
        Self { key: key.to_owned(), hive: Hive::AllUsers }
    }
}

#[cfg(windows)]
mod windows {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

    use super::*;

    impl UninstallEntry {
        fn open(&self, access: u32) -> io::Result<Option<RegKey>> {
            let hive = match self.hive {
                Hive::CurrentUser => HKEY_CURRENT_USER,
                Hive::AllUsers => HKEY_LOCAL_MACHINE,
            };
            match RegKey::predef(hive).open_subkey_with_flags(&self.key, access) {
                Ok(key) => Ok(Some(key)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            }
        }

        fn text(&self, name: &str) -> io::Result<Option<String>> {
            let Some(key) = self.open(KEY_READ)? else { return Ok(None) };
            match key.get_value::<String, _>(name) {
                Ok(value) => Ok(Some(value)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            }
        }

        /// The folder Inno Setup installed into (`InstallLocation`), when installed.
        pub fn install_location(&self) -> io::Result<Option<PathBuf>> {
            Ok(self.text("InstallLocation")?.filter(|text| !text.is_empty()).map(PathBuf::from))
        }

        pub fn display_version(&self) -> io::Result<Option<String>> {
            self.text("DisplayVersion")
        }

        /// Writes the name and version numbers, then `DisplayVersion` last, so a partial
        /// failure leaves the version stale and the next start tries again.
        pub fn write(&self, fields: &RecordFields<'_>) -> io::Result<()> {
            let key = self.open(KEY_READ | KEY_WRITE)?.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            key.set_value("DisplayName", &fields.display_name)?;
            for name in ["VersionMajor", "MajorVersion"] {
                key.set_value(name, &fields.major)?;
            }
            for name in ["VersionMinor", "MinorVersion"] {
                key.set_value(name, &fields.minor)?;
            }
            key.set_value("DisplayVersion", &fields.version)
        }
    }
}

#[cfg(not(windows))]
impl UninstallEntry {
    pub fn install_location(&self) -> std::io::Result<Option<PathBuf>> {
        Ok(None)
    }

    pub fn display_version(&self) -> std::io::Result<Option<String>> {
        Ok(None)
    }

    pub fn write(&self, _fields: &RecordFields<'_>) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_missing_entry_reads_as_not_installed() {
        let entry = UninstallEntry::new(r"Software\reixa-tests\no-such-entry");
        assert_eq!(entry.install_location().unwrap(), None);
        assert_eq!(entry.display_version().unwrap(), None);
    }
}
