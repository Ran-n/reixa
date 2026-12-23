/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:23.770591
+ Revised: 	2026/12/23 13:01:52.555243
*/

//! Reads and writes one JSON file. A write replaces the file whole; a file that can't be read is kept aside.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

#[derive(Debug)]
pub enum Loaded<T> {
    Found(T),
    /// There is no file yet.
    Missing,
    /// The file is damaged; it was moved here.
    Damaged(PathBuf),
}

/// # Errors
/// When the file exists but can't be opened, or a damaged one can't be moved aside.
pub fn load<T: DeserializeOwned>(file: &Path) -> io::Result<Loaded<T>> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(e) => return Err(e),
    };
    if let Ok(value) = serde_json::from_slice(&bytes) {
        return Ok(Loaded::Found(value));
    }
    let aside = file.with_extension("damaged.json");
    fs::rename(file, &aside)?;
    Ok(Loaded::Damaged(aside))
}

/// # Errors
/// When the folder or the file can't be written; the old file is then still whole.
pub fn save<T: Serialize>(file: &Path, value: &T) -> io::Result<()> {
    let folder = file.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer_pretty(&mut new, value)?;
    new.flush()?;
    new.as_file().sync_all()?;
    new.persist(file).map_err(|e| e.error)?;
    Ok(())
}
