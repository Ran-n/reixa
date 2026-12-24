/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.943418
+ Revised: 	2026/12/24 23:19:10.347987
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
    launch(program, arguments, None)
}

/// Like [`launch_detached_pid`], with `temp` as the program's folder for temporary files.
pub fn launch_detached_with_temp(program: &Path, arguments: &[String], temp: &Path) -> io::Result<u32> {
    launch(program, arguments, Some(temp))
}

fn launch(program: &Path, arguments: &[String], temp: Option<&Path>) -> io::Result<u32> {
    if !program.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the program doesn't exist".to_owned()));
    }
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(temp) = temp {
        command.env("TMP", temp).env("TEMP", temp);
    }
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

    #[cfg(windows)]
    #[test]
    fn a_program_given_a_temporary_folder_gets_both_of_its_names() {
        let folder = tempfile::tempdir().unwrap();
        let script = folder.path().join("say.cmd");
        std::fs::write(&script, "@echo %TMP%;%TEMP%;>\"%~dp0said.part\"\r\n@ren \"%~dp0said.part\" said.txt\r\n")
            .unwrap();
        let temp = folder.path().join("temp");
        let shell = std::path::PathBuf::from(std::env::var("ComSpec").unwrap());
        let arguments = ["/c".to_owned(), script.display().to_string()];
        launch_detached_with_temp(&shell, &arguments, &temp).unwrap();
        let said = folder.path().join("said.txt");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !said.exists() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let temp = temp.display();
        assert_eq!(std::fs::read_to_string(&said).unwrap().trim(), format!("{temp};{temp};"));
    }
}
