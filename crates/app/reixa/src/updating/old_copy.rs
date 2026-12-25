/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:40:53.081128
+ Revised: 	2026/12/25 16:57:41.272851
*/

//! The all-users copy a per-user copy can leave behind: an all-users install (Program Files) and a
//! per-user install both record Reixa, and the all-users record names another folder. Only a per-user
//! installed copy offers its removal, and only of an older version: one as new or newer was put there on
//! purpose, for everybody. A portable copy and the all-users copy itself never offer it.

use std::path::{Path, PathBuf};

use reixa_ui_update::OldCopy;
use reixa_update::InstallRecord;
use semver::Version;

use super::record::WindowsRecord;

const LOG: &str = "reixa::update";
/// The uninstaller Inno Setup writes into an installed copy's folder.
const UNINSTALLER: &str = "unins000.exe";

/// The old all-users copy beside this program, when the records and the folder allow removing it.
pub fn find(program: &Path) -> Option<OldCopy> {
    let folder = program.parent()?;
    let per_user = installed_folder(&WindowsRecord::per_user());
    let all_users = WindowsRecord::all_users();
    let location = installed_folder(&all_users);
    offer_for(folder, per_user.as_deref(), location.as_deref())
        .filter(|_| is_older(&all_users, env!("CARGO_PKG_VERSION")))
}

/// Whether the record is of a version before `running`. One that doesn't say counts as no: removing it would take it from everybody.
fn is_older(record: &dyn InstallRecord, running: &str) -> bool {
    let recorded = record.version().inspect_err(|error| {
        log::warn!(target: LOG, "the all-users copy's version couldn't be read: {error}");
    });
    let recorded = recorded.ok().flatten().and_then(|version| Version::parse(&version).ok());
    recorded.zip(Version::parse(running).ok()).is_some_and(|(recorded, running)| recorded < running)
}

/// The decision, from the folders the records name. `None` unless this program is the per-user
/// installed copy, the all-users record names another folder, and that folder has its uninstaller.
fn offer_for(folder: &Path, per_user: Option<&Path>, all_users: Option<&Path>) -> Option<OldCopy> {
    if !per_user.is_some_and(|per_user| same_folder(per_user, folder)) {
        return None;
    }
    let location = all_users.filter(|all_users| !same_folder(all_users, folder))?;
    let uninstaller = location.join(UNINSTALLER);
    if !uninstaller.is_file() {
        log::warn!(target: LOG, "an old all-users copy is recorded, but its uninstaller isn't there");
        return None;
    }
    Some(OldCopy { location: location.to_owned(), uninstaller })
}

/// The folder a record names; a record that can't be read is logged and counts as none.
fn installed_folder(record: &dyn InstallRecord) -> Option<PathBuf> {
    match record.installed_folder() {
        Ok(folder) => folder,
        Err(error) => {
            log::warn!(target: LOG, "the installed-app record couldn't be read: {error}");
            None
        }
    }
}

/// Whether two folders are the same one: Windows paths don't tell case, and a trailing separator
/// makes no difference.
fn same_folder(a: &Path, b: &Path) -> bool {
    let trim = |path: &Path| path.to_string_lossy().trim_end_matches(['\\', '/']).to_ascii_lowercase();
    trim(a) == trim(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed_copy(folder: &Path) -> PathBuf {
        std::fs::create_dir_all(folder).expect("the folder");
        folder.to_owned()
    }

    #[test]
    fn a_per_user_copy_offers_the_all_users_copy_with_its_uninstaller() {
        let root = tempfile::tempdir().expect("a folder");
        let local = installed_copy(&root.path().join("local"));
        let programs = installed_copy(&root.path().join("programs"));
        std::fs::write(programs.join(UNINSTALLER), b"uninstaller").expect("the uninstaller");
        let offered = offer_for(&local, Some(&local), Some(&programs)).expect("an old copy");
        assert_eq!(offered, OldCopy { location: programs.clone(), uninstaller: programs.join(UNINSTALLER) });
    }

    #[test]
    fn a_portable_copy_never_offers_one() {
        let root = tempfile::tempdir().expect("a folder");
        let programs = installed_copy(&root.path().join("programs"));
        std::fs::write(programs.join(UNINSTALLER), b"uninstaller").expect("the uninstaller");
        assert_eq!(offer_for(&root.path().join("portable"), None, Some(&programs)), None);
    }

    #[test]
    fn the_all_users_copy_itself_never_offers_one() {
        let root = tempfile::tempdir().expect("a folder");
        let programs = installed_copy(&root.path().join("programs"));
        std::fs::write(programs.join(UNINSTALLER), b"uninstaller").expect("the uninstaller");
        assert_eq!(offer_for(&programs, Some(&programs), Some(&programs)), None);
        assert_eq!(offer_for(&programs, None, Some(&programs)), None);
    }

    #[test]
    fn a_recorded_copy_without_its_uninstaller_is_not_offered() {
        let root = tempfile::tempdir().expect("a folder");
        let local = installed_copy(&root.path().join("local"));
        let programs = installed_copy(&root.path().join("programs"));
        assert_eq!(offer_for(&local, Some(&local), Some(&programs)), None);
    }

    #[test]
    fn only_an_older_all_users_copy_is_offered() {
        struct Recorded(Result<Option<String>, String>);
        impl InstallRecord for Recorded {
            fn installed_folder(&self) -> Result<Option<PathBuf>, String> {
                Ok(None)
            }
            fn version(&self) -> Result<Option<String>, String> {
                self.0.clone()
            }
            fn write(&self, _: &reixa_update::RecordValues) -> Result<(), String> {
                Ok(())
            }
        }
        let older = |version: &str| is_older(&Recorded(Ok(Some(version.to_owned()))), "0.10.0");
        assert!(older("0.9.0"), "compared as versions, not as text");
        assert!(!older("0.10.0"));
        assert!(!older("0.11.0"));
        assert!(!older("unknown"));
        assert!(!is_older(&Recorded(Ok(None)), "0.10.0"));
        assert!(!is_older(&Recorded(Err("denied".to_owned())), "0.10.0"));
    }

    #[test]
    fn folders_compare_without_case_or_a_trailing_separator() {
        assert!(same_folder(Path::new(r"C:\Program Files\Reixa\"), Path::new(r"c:\program files\reixa")));
        assert!(!same_folder(Path::new(r"C:\Program Files\Reixa"), Path::new(r"C:\Program Files\Reixa2")));
    }
}
