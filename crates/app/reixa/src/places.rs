/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:47:55.217018
+ Revised: 	2026/12/23 21:47:55.217018
*/

//! Where Reixa keeps its files, and the one file that moved.

use std::path::{Path, PathBuf};

const LAYOUTS: &str = "reixa.json";
/// Breren's folder, shared with the licence client, which keeps `licence.dat` in it.
const FOLDER: &str = r"Breren\reixa";

/// The folders of this copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// The layouts, the updater's settings and the log.
    pub data: PathBuf,
    /// Downloads, which may be deleted at any time.
    pub cache: PathBuf,
    pub copy: Copy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copy {
    Real,
    /// Started with `REIXA_DATA`, by a test or to try a build beside the real one: it goes nowhere by itself
    /// and touches no entry of the real one.
    Trial,
}

impl Places {
    #[must_use]
    pub fn find() -> Self {
        if let Some(folder) = std::env::var_os("REIXA_DATA") {
            let data = PathBuf::from(folder);
            return Self { cache: data.join("cache"), data, copy: Copy::Trial };
        }
        let of = |name| PathBuf::from(std::env::var_os(name).unwrap_or_default());
        Self { data: of("APPDATA").join(FOLDER), cache: of("LOCALAPPDATA").join(FOLDER), copy: Copy::Real }
    }

    #[must_use]
    pub fn layouts(&self) -> PathBuf {
        self.data.join(LAYOUTS)
    }

    #[must_use]
    pub fn updater(&self) -> PathBuf {
        self.data.join("updates.json")
    }

    /// The name of the logon entry and of the running copy's mark.
    #[must_use]
    pub const fn entry(&self) -> &'static str {
        match self.copy {
            Copy::Real => "Reixa",
            Copy::Trial => "ReixaTrial",
        }
    }

    /// Before 0.1.0 the layouts were in `%APPDATA%\reixa`; brings them here once.
    pub fn bring_old_layouts(&self) {
        if self.copy == Copy::Real
            && let Some(roaming) = std::env::var_os("APPDATA")
        {
            bring(&Path::new(&roaming).join("reixa").join(LAYOUTS), &self.layouts());
        }
    }
}

/// Moves `old` to `new`, unless there is a `new` already.
fn bring(old: &Path, new: &Path) {
    if new.exists() || !old.exists() {
        return;
    }
    let made = new.parent().map_or(Ok(()), std::fs::create_dir_all);
    match made.and_then(|()| std::fs::rename(old, new)) {
        Ok(()) => log::info!("the layouts moved to {}", new.display()),
        Err(error) => log::error!("the layouts couldn't be moved from {}: {error}", old.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_layouts_are_brought_once_and_never_over_newer_ones() {
        let folder = tempfile::tempdir().expect("a folder");
        let (old, new) = (folder.path().join("old.json"), folder.path().join("deep").join("new.json"));
        std::fs::write(&old, "first").expect("written");
        bring(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).expect("moved"), "first");
        assert!(!old.exists());
        std::fs::write(&old, "second").expect("written");
        bring(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).expect("kept"), "first");
    }
}
