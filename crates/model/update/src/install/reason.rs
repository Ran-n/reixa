/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 09:24:06.466993
+ Revised: 	2026/12/24 23:35:34.603532
*/

//! The administrator's note: one line in the program's own folder, written by the helper when it
//! stops with exit code 1 or 3, and read by the app. It never goes to the user's download folder,
//! which another program could turn into a link. The app can't delete it, so the helper removes the
//! last one as it starts. The app still treats it as untrusted: it is size-capped, only its first
//! line is used, and only a known code is turned into a translated sentence. The detail is for the log.

use std::io::{self, Read, Write};
use std::path::Path;

/// The note's file name, in the program's folder.
pub const REASON_NOTE: &str = "reixa-update.reason";
/// The most the app reads from a note; a longer file is cut off.
const NOTE_LIMIT: u64 = 512;

/// Why the helper stopped, as a stable code the app can translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperReason {
    /// The download isn't a plain file of the update folder.
    Refused,
    /// The signature isn't from a trusted release key, or isn't readable.
    Unsigned,
    /// The signed statement names another file, another version, or isn't a statement.
    WrongStatement,
    /// The version isn't newer than this copy's.
    NotNewer,
    /// The copy beside the program doesn't match the signed download.
    Checksum,
    /// The swap into the program's place failed.
    ReplaceFailed,
    /// The program was replaced, but the all-users record wasn't brought to the new version.
    Record,
    /// The setup of an earlier update is still running.
    Busy,
    /// The setup couldn't be copied beside the program, or couldn't be started.
    Setup,
}

impl HelperReason {
    pub fn code(self) -> &'static str {
        match self {
            HelperReason::Refused => "refused",
            HelperReason::Unsigned => "unsigned",
            HelperReason::WrongStatement => "wrong-statement",
            HelperReason::NotNewer => "not-newer",
            HelperReason::Checksum => "checksum",
            HelperReason::ReplaceFailed => "replace-failed",
            HelperReason::Record => "record",
            HelperReason::Busy => "busy",
            HelperReason::Setup => "setup",
        }
    }

    pub fn from_code(code: &str) -> Option<HelperReason> {
        [
            HelperReason::Refused,
            HelperReason::Unsigned,
            HelperReason::WrongStatement,
            HelperReason::NotNewer,
            HelperReason::Checksum,
            HelperReason::ReplaceFailed,
            HelperReason::Record,
            HelperReason::Busy,
            HelperReason::Setup,
        ]
        .into_iter()
        .find(|reason| reason.code() == code)
    }
}

/// What the note says: a known reason when the code is one, and the English detail for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub reason: Option<HelperReason>,
    pub detail: String,
}

/// Writes the note into the program's folder, as a file created fresh.
pub fn write_note(folder: &Path, reason: HelperReason, detail: &str) -> io::Result<()> {
    let mut file = reixa_desktop::create_fresh(&folder.join(REASON_NOTE))?;
    // One line: control characters in the detail become spaces; the separator is written by us.
    let detail: String = detail.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    writeln!(file, "{}\t{detail}", reason.code())
}

/// Removes the note of an earlier run, so that it is never read as this one's.
pub fn clear_note(folder: &Path) -> io::Result<()> {
    match std::fs::remove_file(folder.join(REASON_NOTE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Reads the note in the program's folder. `None` when there is none; an error when it can't be read
/// (the caller logs it: see `install::elevation`).
pub fn read_note(folder: &Path) -> io::Result<Option<Note>> {
    let mut bytes = Vec::new();
    match std::fs::File::open(folder.join(REASON_NOTE)) {
        Ok(file) => file.take(NOTE_LIMIT).read_to_end(&mut bytes)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    // Lossy: the cap can cut a character in two, which must not cost the reason code before it.
    Ok(parse_note(&String::from_utf8_lossy(&bytes)))
}

/// Reads the first line: `code<TAB>detail`. Unknown codes keep the detail and have no reason.
pub fn parse_note(text: &str) -> Option<Note> {
    let line = text.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    let (code, detail) = line.split_once('\t').unwrap_or((line, ""));
    Some(Note { reason: HelperReason::from_code(code), detail: detail.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for reason in [
            HelperReason::Refused,
            HelperReason::Unsigned,
            HelperReason::WrongStatement,
            HelperReason::NotNewer,
            HelperReason::Checksum,
            HelperReason::ReplaceFailed,
            HelperReason::Record,
            HelperReason::Busy,
            HelperReason::Setup,
        ] {
            assert_eq!(HelperReason::from_code(reason.code()), Some(reason));
        }
        assert_eq!(HelperReason::from_code("bogus"), None);
    }

    #[test]
    fn an_unknown_code_keeps_its_detail_for_the_log() {
        let note = parse_note("bogus\tsomething odd\r\nsecond line").unwrap();
        assert_eq!(note, Note { reason: None, detail: "something odd".to_owned() });
        assert_eq!(parse_note("   \n"), None);
    }

    #[test]
    fn a_note_replaces_the_last_one_and_is_cleared() {
        let folder = tempfile::tempdir().unwrap();
        clear_note(folder.path()).expect("nothing to clear is fine");
        write_note(folder.path(), HelperReason::Record, "left from before").unwrap();
        write_note(folder.path(), HelperReason::Checksum, "the copy\tdidn't\nmatch").unwrap();
        let note = read_note(folder.path()).unwrap().unwrap();
        assert_eq!(note.reason, Some(HelperReason::Checksum));
        assert_eq!(note.detail, "the copy didn't match");
        clear_note(folder.path()).unwrap();
        assert_eq!(read_note(folder.path()).unwrap(), None);
    }

    #[test]
    fn a_long_note_cut_inside_a_character_still_gives_its_reason() {
        let folder = tempfile::tempdir().unwrap();
        // "checksum" + tab is 9 bytes; 251 two-byte characters put a cut at byte 512 mid-character.
        write_note(folder.path(), HelperReason::Checksum, &"é".repeat(300)).unwrap();
        let note = read_note(folder.path()).unwrap().unwrap();
        assert_eq!(note.reason, Some(HelperReason::Checksum));
    }

    #[test]
    fn a_file_planted_at_the_note_name_is_never_written_through() {
        let folder = tempfile::tempdir().unwrap();
        let outside = folder.path().join("elsewhere.txt");
        std::fs::write(&outside, b"keep").unwrap();
        std::fs::hard_link(&outside, folder.path().join(REASON_NOTE)).unwrap();
        write_note(folder.path(), HelperReason::Checksum, "detail").unwrap();
        assert_eq!(std::fs::read(&outside).unwrap(), b"keep");
    }
}
