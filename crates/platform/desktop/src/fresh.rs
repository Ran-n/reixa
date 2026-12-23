/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 16:16:43.058217
+ Revised: 	2026/12/23 21:48:06.625092
*/

//! Files created fresh: whatever stood at the name (a file left by an interrupted run, or a link
//! someone put there) is removed first, and the new file is created exclusively, so nothing is ever
//! written through a link.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

/// A new, empty file at `path`, open for writing; what stood there before is removed, not followed.
pub fn create_fresh(path: &Path) -> io::Result<File> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// `from` copied into a file created fresh at `to`.
pub fn copy_fresh(from: &Path, to: &Path) -> io::Result<u64> {
    io::copy(&mut File::open(from)?, &mut create_fresh(to)?)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn a_file_in_the_way_is_replaced_and_a_missing_one_is_created() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("note");
        create_fresh(&path).unwrap().write_all(b"first").unwrap();
        create_fresh(&path).unwrap().write_all(b"second").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
        let copy = folder.path().join("copy");
        assert_eq!(copy_fresh(&path, &copy).unwrap(), 6);
        assert_eq!(std::fs::read(&copy).unwrap(), b"second");
    }

    #[test]
    fn a_hard_link_at_the_name_is_removed_not_written_through() {
        // A hard link needs no special rights, so this runs everywhere; a symbolic link is
        // removed the same way (remove_file takes the link, not what it points at).
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("target");
        std::fs::write(&target, b"keep").unwrap();
        let link = folder.path().join("link");
        std::fs::hard_link(&target, &link).unwrap();
        create_fresh(&link).unwrap().write_all(b"new").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"keep");
        assert_eq!(std::fs::read(&link).unwrap(), b"new");
    }
}
