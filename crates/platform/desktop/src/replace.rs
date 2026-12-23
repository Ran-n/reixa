/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:27.079997
+ Revised: 	2026/12/23 21:48:09.602093
*/

//! Replacing a program file. The swap order is in [`crate::swap`]: the copy first, then the old
//! program aside, so a failure never leaves the app without a program.

use std::io;
use std::path::{Path, PathBuf};

use crate::swap::{StdOps, swap_in};

/// Puts `new_program` in place of `program`, after `verify` has checked the copy beside it. On Unix
/// the new file is made executable (755) first. Returns where the old program was moved to; the
/// caller decides when it goes (see [`schedule_removal`]).
pub fn replace_program(
    program: &Path,
    new_program: &Path,
    verify: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(new_program, std::fs::Permissions::from_mode(0o755))?;
    }
    swap_in(program, new_program, &StdOps, verify)
}

/// Deletes `path` once the process that holds it has exited. On Windows a running `.exe` can't be
/// deleted, but it can be renamed; the crate renames it out of the way and a short-lived helper
/// deletes it after this process ends. The running program is the one holding its own old copy.
pub fn schedule_removal(path: &Path) -> io::Result<()> {
    self_replace::self_delete_at(path)
}
