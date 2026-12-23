/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 07:48:25.432297
+ Revised: 	2026/12/23 21:48:09.714363
*/

//! Named mutexes that mark the app as running, for the installer: Uninstall checks for the one
//! named after its install folder (`CheckForMutexes` in `packaging/windows/reixa.iss`) and
//! asks the user to quit first; Setup closes a running copy itself (`CloseApplications=force`).
//! Named per folder, a copy elsewhere (a portable one, or the installer test's beside a real
//! install) never holds up another folder's uninstall. The plain name is held too, for a check
//! that doesn't know the folder. It isn't a single-instance lock: it only says "running".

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

/// Held until the process ends: the system closes the handles then, which is what the installer
/// relies on (Inno Setup's docs advise against closing them earlier).
pub struct RunningMark {
    #[cfg(windows)]
    _handles: Vec<isize>,
}

impl RunningMark {
    /// Creates (or opens) the plain mutex and the one named after this program's folder. A folder
    /// that can't be told is logged; the plain mark still holds.
    pub fn hold() -> std::io::Result<RunningMark> {
        let mut names = vec![RUNNING_MUTEX.to_owned()];
        match std::env::current_exe() {
            Ok(program) => names.extend(program.parent().map(folder_mutex_name)),
            Err(error) => {
                tracing::warn!(target: "reixa::desktop", %error, "the program's folder is unknown; only the plain running mark is held")
            }
        }
        #[cfg(windows)]
        {
            let mut handles = vec![create_mutex(RUNNING_MUTEX)?];
            handles.extend(names[1..].iter().filter_map(|name| folder_mark(name)));
            Ok(RunningMark { _handles: handles })
        }
        #[cfg(not(windows))]
        {
            drop(names);
            Ok(RunningMark {})
        }
    }
}

/// The folder's mark, which this version's uninstaller checks. Without it (a name past the
/// system's length limit) the plain mark still says "running" to older ones: logged, not fatal.
#[cfg(windows)]
fn folder_mark(name: &str) -> Option<isize> {
    create_mutex(name)
        .inspect_err(
            |error| tracing::warn!(target: "reixa::desktop", %error, "the folder's running mark couldn't be made"),
        )
        .ok()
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
