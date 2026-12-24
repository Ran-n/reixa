/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.509366
+ Revised: 	2026/12/24 23:34:00.389435
*/

//! Running this program again as an administrator, for a folder only an administrator may write.
//! The Windows prompt is the user's; a declined prompt is reported with [`ERROR_CANCELLED`].

use std::io;
use std::path::Path;

mod quote;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
use quote::join_arguments;

/// The Windows error a declined elevation prompt gives (`ERROR_CANCELLED`).
pub const ERROR_CANCELLED: i32 = 1223;
/// The one it gives where a policy refuses every such request without asking (`ERROR_ACCESS_DISABLED_BY_POLICY`).
pub const ERROR_REFUSED_BY_POLICY: i32 = 1260;

/// Runs `program` with `arguments` as an administrator, waits for it, and returns its exit code.
pub fn run_elevated(program: &Path, arguments: &[String]) -> io::Result<u32> {
    run_elevated_platform(program, &join_arguments(arguments))
}

#[cfg(windows)]
fn run_elevated_platform(program: &Path, parameters: &str) -> io::Result<u32> {
    windows::run(program, parameters)
}

#[cfg(not(windows))]
fn run_elevated_platform(_program: &Path, _parameters: &str) -> io::Result<u32> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}
