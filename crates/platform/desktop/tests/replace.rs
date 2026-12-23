/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:27.198402
+ Revised: 	2026/12/23 21:48:12.130353
*/

use std::process::Command;

/// A child process replaces its own executable; afterwards the file holds the new bytes.
#[test]
fn a_child_process_replaces_its_own_program() {
    let folder = tempfile::tempdir().unwrap();
    let probe = folder.path().join(if cfg!(windows) { "probe.exe" } else { "probe" });
    std::fs::copy(env!("CARGO_BIN_EXE_reixa-replace-probe"), &probe).unwrap();
    let new_program = folder.path().join("new-program");
    std::fs::write(&new_program, b"the new version").unwrap();

    let status = Command::new(&probe).arg(&new_program).status().unwrap();

    assert!(status.success());
    assert_eq!(std::fs::read(&probe).unwrap(), b"the new version");
}
