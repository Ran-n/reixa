/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.201825
+ Revised: 	2026/12/23 21:48:09.592419
*/

//! Putting a new program file in place of an existing one. The new file is copied whole beside the
//! old one first; the old one is then moved aside, and the new one moved into its name. A failure
//! at any step leaves the old program in place (or puts it back), so a full disk never leaves no
//! program. Nothing here calls the operating system's self-delete: that is the caller's choice.

use std::io;
use std::path::{Path, PathBuf};

/// Beside the program while the new copy is made; renamed into the program's name when complete.
pub const STAGED: &str = ".new";
/// The old program after it is moved aside. The start-up cleanup removes it once it is not running.
pub const ASIDE: &str = ".old";
/// The write test that tells whether this user may write beside the program.
pub const PROBE: &str = ".probe";

/// The file operations a swap needs. [`StdOps`] is the real file system; tests inject failures.
pub trait SwapOps {
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove(&self, path: &Path) -> io::Result<()>;
    /// Has the system delete `path` at the next restart, for a file in use now (the old program
    /// an elevated update moved aside). Nothing is run to do it. Fakes need not do anything.
    fn delete_at_restart(&self, _path: &Path) -> io::Result<()> {
        Ok(())
    }
}

/// The real file system.
pub struct StdOps;

impl SwapOps for StdOps {
    /// Writes into a file it creates itself (`create_new`), never into one already there: a link
    /// planted at `to` would otherwise make an elevated copy write to the link's target.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut source = std::fs::File::open(from)?;
        let mut target = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
        io::copy(&mut source, &mut target)?;
        target.sync_all()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn delete_at_restart(&self, path: &Path) -> io::Result<()> {
        delete_at_restart(path)
    }
}

/// `MoveFileExW` with no destination and `MOVEFILE_DELAY_UNTIL_REBOOT`: the system deletes the file
/// as it starts next. Needs administrator rights, which the elevated helper has.
#[cfg(windows)]
fn delete_at_restart(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
    // SAFETY: a null-terminated path that outlives the call, and no destination (null): delete.
    let scheduled = unsafe { MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    if scheduled == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

#[cfg(not(windows))]
fn delete_at_restart(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// `path` with `suffix` added to its file name, in the same folder.
pub fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Replaces `program` with the file `new_file`. `verify` looks at the copy beside the program before
/// anything is moved, so the bytes checked are the bytes put in place. Returns where the old program
/// was moved to; the caller decides when it goes.
pub fn swap_in(
    program: &Path,
    new_file: &Path,
    ops: &dyn SwapOps,
    verify: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let staged = sibling(program, STAGED);
    let aside = sibling(program, ASIDE);
    stage(new_file, &staged, ops, verify)?;
    if let Err(error) = move_aside(program, &aside, ops) {
        discard(&staged, ops);
        return Err(error);
    }
    if let Err(error) = ops.rename(&staged, program) {
        let restored = ops.rename(&aside, program);
        discard(&staged, ops);
        return Err(placement_error(error, &aside, restored));
    }
    Ok(aside)
}

/// Copies the new file beside the program and checks the copy; a failed copy is removed.
fn stage(
    new_file: &Path,
    staged: &Path,
    ops: &dyn SwapOps,
    verify: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    // Whatever is at the staged name goes first, a link included (removing a link removes only the
    // link); the copy then creates the file afresh.
    match ops.remove(staged) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(with_context(error, "an earlier copy beside the program couldn't be removed")),
    }
    let result = ops
        .copy(new_file, staged)
        .map_err(|error| with_context(error, "the new program couldn't be copied beside the old one"))
        .and_then(|()| verify(staged));
    if result.is_err() {
        discard(staged, ops);
    }
    result
}

/// Clears an earlier old copy, then moves the running program to the aside name.
fn move_aside(program: &Path, aside: &Path, ops: &dyn SwapOps) -> io::Result<()> {
    match ops.remove(aside) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(with_context(error, "an earlier old copy beside the program couldn't be removed")),
    }
    ops.rename(program, aside).map_err(|error| with_context(error, "the old program couldn't be moved aside"))
}

/// The error for a failed final move: says whether the old program is back in place.
fn placement_error(error: io::Error, aside: &Path, restored: io::Result<()>) -> io::Error {
    match restored {
        Ok(()) => with_context(error, "the new program couldn't be put in place; the old program is back"),
        Err(restore) => with_context(
            error,
            &format!(
                "the new program couldn't be put in place, and the old one couldn't be put back ({restore}); \
                 rename {} back to its name",
                file_name(aside)
            ),
        ),
    }
}

/// Deletes a temporary file; a failure is logged, since the start-up cleanup removes it later.
pub(crate) fn discard(path: &Path, ops: &dyn SwapOps) {
    match ops.remove(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(target: "reixa::update", file = %file_name(path), %error,
                "a temporary program file couldn't be deleted; it is removed at the next start");
        }
    }
}

/// The file name alone, for logs and messages: the folder path holds the user's name.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| "?".to_owned(), |name| name.to_string_lossy().into_owned())
}

fn with_context(error: io::Error, context: &str) -> io::Error {
    io::Error::new(error.kind(), format!("{context}: {error}"))
}

#[cfg(test)]
mod tests;
