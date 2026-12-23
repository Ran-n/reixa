/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.279377
+ Revised: 	2026/12/23 21:48:10.591933
*/

use super::*;

/// Fails the step that moves the new file into the program's name, and nothing else.
struct FailPlacement {
    program: PathBuf,
}

impl SwapOps for FailPlacement {
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        StdOps.copy(from, to)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if to == self.program && from.to_string_lossy().ends_with(STAGED) {
            return Err(io::Error::new(io::ErrorKind::StorageFull, "disk full"));
        }
        StdOps.rename(from, to)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        StdOps.remove(path)
    }
}

/// Fails the final move and the move back, so the old program stays only at its aside name.
struct FailPlacementAndRestore {
    program: PathBuf,
}

impl SwapOps for FailPlacementAndRestore {
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        StdOps.copy(from, to)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let placing = to == self.program && from.to_string_lossy().ends_with(STAGED);
        let restoring = to == self.program && from.to_string_lossy().ends_with(ASIDE);
        if placing || restoring {
            return Err(io::Error::other("the disk went away"));
        }
        StdOps.rename(from, to)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        StdOps.remove(path)
    }
}

fn accept(_: &Path) -> io::Result<()> {
    Ok(())
}

fn folder_with_program(old: &[u8]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("reixa.exe");
    let new_file = folder.path().join("download");
    std::fs::write(&program, old).unwrap();
    std::fs::write(&new_file, b"the new version").unwrap();
    (folder, program, new_file)
}

#[test]
fn a_swap_puts_the_new_file_in_place_and_keeps_the_old_one_aside() {
    let (folder, program, new_file) = folder_with_program(b"the old version");
    let aside = swap_in(&program, &new_file, &StdOps, &accept).unwrap();
    assert_eq!(std::fs::read(&program).unwrap(), b"the new version");
    assert_eq!(std::fs::read(&aside).unwrap(), b"the old version");
    assert_eq!(aside, folder.path().join("reixa.exe.old"));
    assert!(!sibling(&program, STAGED).exists());
}

#[test]
fn a_failed_final_move_puts_the_old_program_back() {
    let (folder, program, new_file) = folder_with_program(b"the old version");
    let ops = FailPlacement { program: program.clone() };
    let error = swap_in(&program, &new_file, &ops, &accept).unwrap_err();
    assert!(error.to_string().contains("the old program is back"), "{error}");
    assert_eq!(std::fs::read(&program).unwrap(), b"the old version");
    assert!(!sibling(&program, STAGED).exists());
    assert!(!folder.path().join("reixa.exe.old").exists());
}

#[test]
fn a_failed_restore_says_where_the_old_program_is() {
    let (folder, program, new_file) = folder_with_program(b"the old version");
    let ops = FailPlacementAndRestore { program: program.clone() };
    let error = swap_in(&program, &new_file, &ops, &accept).unwrap_err();
    let text = error.to_string();
    assert!(text.contains("couldn't be put back"), "{text}");
    assert!(text.contains("rename reixa.exe.old back to its name"), "{text}");
    assert!(!program.exists(), "the program's name is empty until it is renamed back");
    assert_eq!(std::fs::read(folder.path().join("reixa.exe.old")).unwrap(), b"the old version");
    assert!(!sibling(&program, STAGED).exists());
}

#[test]
fn a_failed_copy_leaves_the_program_untouched() {
    let (folder, program, _) = folder_with_program(b"the old version");
    let missing = folder.path().join("no-such-download");
    assert!(swap_in(&program, &missing, &StdOps, &accept).is_err());
    assert_eq!(std::fs::read(&program).unwrap(), b"the old version");
    assert!(!sibling(&program, STAGED).exists());
    assert!(!sibling(&program, ASIDE).exists());
}

#[test]
fn a_refused_check_replaces_nothing_and_removes_the_copy() {
    let (folder, program, new_file) = folder_with_program(b"the old version");
    let refuse = |_: &Path| Err(io::Error::other("changed"));
    assert!(swap_in(&program, &new_file, &StdOps, &refuse).is_err());
    assert_eq!(std::fs::read(&program).unwrap(), b"the old version");
    assert!(!sibling(&program, STAGED).exists());
    assert!(!folder.path().join("reixa.exe.old").exists());
}

#[test]
fn an_earlier_old_copy_is_replaced() {
    let (folder, program, new_file) = folder_with_program(b"the old version");
    std::fs::write(folder.path().join("reixa.exe.old"), b"older").unwrap();
    swap_in(&program, &new_file, &StdOps, &accept).unwrap();
    assert_eq!(std::fs::read(folder.path().join("reixa.exe.old")).unwrap(), b"the old version");
}

#[test]
fn sibling_keeps_the_folder_and_adds_the_suffix() {
    assert_eq!(sibling(Path::new("a/reixa.exe"), ".new"), Path::new("a/reixa.exe.new"));
}

/// A file planted at the staged name and linked to another file: the swap writes a file of its own,
/// so the linked file keeps its bytes (an elevated swap would otherwise write into it).
#[test]
fn a_file_planted_at_the_staged_name_is_never_written_through() {
    let (folder, program, new_file) = folder_with_program(b"the old version");
    let victim = folder.path().join("victim");
    std::fs::write(&victim, b"precious").unwrap();
    std::fs::hard_link(&victim, sibling(&program, STAGED)).unwrap();
    swap_in(&program, &new_file, &StdOps, &accept).unwrap();
    assert_eq!(std::fs::read(&victim).unwrap(), b"precious");
    assert_eq!(std::fs::read(&program).unwrap(), b"the new version");
}
