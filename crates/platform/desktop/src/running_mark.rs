/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 07:48:25.432297
+ Revised: 	2026/12/25 03:53:37.386956
*/

//! Named mutexes that mark the app as running, for the installer: Uninstall checks for the one
//! named after its install folder (`CheckForMutexes` in `packaging/windows/reixa.iss`) and
//! asks the user to quit first; Setup asks a running copy to quit itself (`--quit`), and stops if it doesn't.
//! Named per folder, a copy elsewhere (a portable one, or the installer test's beside a real
//! install) never holds up another folder's uninstall. The plain name is held too, for a check
//! that doesn't know the folder. A copy for all users may be open in another person's session, where
//! those names aren't seen, so the folder's is also held for the whole computer (`Global\`). It isn't
//! a single-instance lock: it only says "running".

use std::path::Path;

/// The plain mutex's name, held by every running copy wherever it is.
pub const RUNNING_MUTEX: &str = "reixa-running";

/// The mutex a copy in `folder` holds; `packaging/windows/reixa.iss` builds the same name
/// from `{app}`: the folder's path, ASCII-lowercased (Inno Setup's `Lowercase` changes only A-Z),
/// with `/` for `\` (a mutex name can't hold a backslash) and `;` for `,` (the installer's
/// mutex check takes a comma-separated list), after `reixa-running:`.
pub fn folder_mutex_name(folder: &Path) -> String {
    let path = folder.to_string_lossy().to_ascii_lowercase().replace('\\', "/").replace(',', ";");
    format!("{RUNNING_MUTEX}:{}", path.trim_end_matches('/'))
}

#[cfg(windows)]
mod shared;

/// Held until the process ends: the system closes the handles then, which is what the installer
/// relies on (Inno Setup's docs advise against closing them earlier).
pub struct RunningMark {
    #[cfg(windows)]
    _handles: Vec<isize>,
}

impl RunningMark {
    /// Creates (or opens) the plain mutex and the one named after this program's folder, in this session and
    /// for the whole computer. One that can't be made is logged, and the others are still held.
    pub fn hold() -> RunningMark {
        let folder = std::env::current_exe().map(|program| program.parent().map(folder_mutex_name));
        let folder = folder.unwrap_or_else(|error| {
            tracing::warn!(target: "reixa::desktop", %error, "the program's folder is unknown; only the plain running mark is held");
            None
        });
        #[cfg(windows)]
        {
            let mut marks: Vec<(String, Create)> = vec![(RUNNING_MUTEX.to_owned(), create_mutex)];
            if let Some(name) = folder {
                marks.push((format!(r"Global\{name}"), shared::create));
                marks.push((name, create_mutex));
            }
            RunningMark { _handles: hold_each(&marks) }
        }
        #[cfg(not(windows))]
        {
            drop(folder);
            RunningMark {}
        }
    }
}

/// Makes or opens a mutex by its name.
#[cfg(windows)]
type Create = fn(&str) -> std::io::Result<isize>;

/// Every mark that can be held. One may not be: a name past the system's length limit, or a mutex another account keeps
/// to itself.
#[cfg(windows)]
fn hold_each(marks: &[(String, Create)]) -> Vec<isize> {
    let hold = |(name, create): &(String, Create)| {
        create(name)
            .inspect_err(|error| tracing::warn!(target: "reixa::desktop", %error, "a running mark couldn't be made"))
            .ok()
    };
    marks.iter().filter_map(hold).collect()
}

#[cfg(windows)]
fn create_mutex(name: &str) -> std::io::Result<isize> {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
    // SAFETY: a null-terminated name and no security attributes; nothing of ours is kept.
    let handle = unsafe { windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(handle as isize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_mark_that_cant_be_held_doesnt_cost_the_others() {
        let refuse: Create = |_| Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        let marks: [(String, Create); 3] = [("plain".into(), refuse), ("a".into(), |_| Ok(1)), ("b".into(), |_| Ok(2))];
        assert_eq!(hold_each(&marks), [1, 2]);
    }

    #[test]
    fn a_folder_names_its_mutex_as_the_installer_does() {
        assert_eq!(
            folder_mutex_name(Path::new(r"C:\Users\Ada\AppData\Local\Programs\reixa")),
            "reixa-running:c:/users/ada/appdata/local/programs/reixa"
        );
        assert_eq!(folder_mutex_name(Path::new(r"D:\Ünïcode\")), "reixa-running:d:/Ünïcode");
        assert_eq!(folder_mutex_name(Path::new(r"E:\Smith, Ada\cm")), "reixa-running:e:/smith; ada/cm");
    }
}
