/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.434651
+ Revised: 	2026/12/23 22:16:48.693613
*/

//! Removing what earlier updates left beside the program, at start-up. A file the system refuses
//! to remove (an all-users folder needs an administrator) is kept and logged at info: the next
//! administrator update replaces it.

use std::io;
use std::path::Path;

use crate::swap::{ASIDE, PROBE, STAGED, file_name, sibling};

/// Removes the leftover copies beside `program`, logging each outcome by file name only.
pub fn remove_leftovers(program: &Path) {
    remove_leftovers_with(program, &|path| std::fs::remove_file(path));
}

/// [`remove_leftovers`] with the removal injected, so each outcome can be tested.
pub fn remove_leftovers_with(program: &Path, remove: &dyn Fn(&Path) -> io::Result<()>) {
    for suffix in [STAGED, ASIDE, PROBE] {
        let path = sibling(program, suffix);
        match remove(&path) {
            Ok(()) => {
                tracing::info!(target: "reixa::update", file = %file_name(&path), "removed an update leftover")
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                tracing::info!(target: "reixa::update", file = %file_name(&path), %error,
                    "an update leftover is kept for now: the old copy may still be closing (tried again at the next start), or its folder needs administrator rights (the administrator step's old copy goes at the next Windows restart; anything else waits for a start with the rights)");
            }
            Err(error) => {
                tracing::warn!(target: "reixa::update", file = %file_name(&path), %error,
                    "an update leftover couldn't be removed; it is kept");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_the_leftover_copies_and_keeps_the_program() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("reixa.exe");
        for name in ["reixa.exe", "reixa.exe.old", "reixa.exe.new", "notes.txt"] {
            std::fs::write(folder.path().join(name), b"x").unwrap();
        }
        remove_leftovers(&program);
        let mut left: Vec<String> = std::fs::read_dir(folder.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["notes.txt", "reixa.exe"]);
    }

    #[test]
    fn a_folder_without_leftovers_is_fine() {
        let folder = tempfile::tempdir().unwrap();
        remove_leftovers(&folder.path().join("reixa.exe"));
    }

    #[test]
    fn a_refused_removal_keeps_the_file_and_the_cleanup_goes_on() {
        let program = Path::new("app/reixa.exe");
        let asked = std::cell::RefCell::new(Vec::new());
        let refuse = |path: &Path| {
            asked.borrow_mut().push(path.to_path_buf());
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        };
        remove_leftovers_with(program, &refuse);
        assert_eq!(asked.borrow().len(), 3, "every leftover is tried even when one is refused");
    }

    #[test]
    fn an_unexpected_removal_error_is_logged_and_the_rest_are_tried() {
        let program = Path::new("app/reixa.exe");
        let asked = std::cell::Cell::new(0);
        let fail = |_: &Path| {
            asked.set(asked.get() + 1);
            Err(io::Error::other("disk is odd"))
        };
        remove_leftovers_with(program, &fail);
        assert_eq!(asked.get(), 3);
    }
}
