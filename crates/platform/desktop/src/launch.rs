/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.943418
+ Revised: 	2026/12/23 21:48:07.213946
*/

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

/// Starts `program` on its own: no inherited input or output, and on Windows outside this
/// console and process group, so closing this copy doesn't close it. The error never names the
/// path: it is logged, and the path holds the user's name.
pub fn launch_detached(program: &Path, arguments: &[String]) -> io::Result<()> {
    launch_detached_pid(program, arguments).map(drop)
}

/// Like [`launch_detached`], and returns the new process id, so a note can name the process.
pub fn launch_detached_pid(program: &Path, arguments: &[String]) -> io::Result<u32> {
    if !program.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the program doesn't exist".to_owned()));
    }
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.spawn().map(|child| child.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_program_is_reported() {
        let error = launch_detached(Path::new("no/such/program"), &[]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!error.to_string().contains("such"), "{error}");
    }
}
