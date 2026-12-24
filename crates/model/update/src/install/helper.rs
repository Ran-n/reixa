/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.821863
+ Revised: 	2026/12/24 23:19:09.535755
*/

//! The administrator's half of an update: `reixa --replace-installed <download>`. It runs
//! before any window, log file or single-instance lock, logs to the terminal only, and reports by
//! exit code and by a note in the program's own folder, which the app that started it reads.
//!
//! Trust comes from the signature, never from the arguments. The only argument is the download,
//! which must be an ordinary file named as a download, directly in a folder that is not a link. Its
//! `<download>.minisig` must be signed by a built-in release key, and its trusted comment must name
//! this build's portable file or setup for a version newer than this copy's. The download is read
//! once, into memory, and checked there (BLAKE3 against the signed hash, BLAKE2b-512 against the
//! signature); only the checked bytes are written, beside the program. A portable file is then
//! swapped in; nothing here runs it. A setup is started detached with the installer's own switches;
//! the helper does not wait for it, since the setup waits for the closing copy, which ends only
//! after this helper.
//!
//! Nothing is written or deleted in the download's folder: it is the user's, and any program of
//! theirs could make a link of it after it was checked.

use std::io::{self, Write};
use std::path::Path;

use reixa_desktop::{SwapOps, create_fresh, swap_in};
use semver::Version;

use crate::download::Limits;
use crate::install::elevation::{EXIT_DONE, EXIT_FAILED, EXIT_SWAPPED};
use crate::install::reason::{HelperReason, clear_note, write_note};
use crate::install::replacing::{copy_has_hash, has_blake3};
use crate::registration::{InstallRecord, sync_registration};
use crate::signature::hashes::digest;
use crate::signature::minisign::{MinisignSignature, Statement, accept_file, accept_signed, parse};
use crate::signature::{PublicKey, SignatureError};
use crate::target::{Form, Target, asset_name};

mod launching;
mod vet;

/// The helper's outcome; its exit code is [`HelperExit::code`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperExit {
    Done,
    Failed,
    /// Swapped, but the installed-app record could not be brought to the new version.
    Swapped,
}

impl HelperExit {
    pub fn code(self) -> u32 {
        match self {
            HelperExit::Done => EXIT_DONE,
            HelperExit::Failed => EXIT_FAILED,
            HelperExit::Swapped => EXIT_SWAPPED,
        }
    }
}

/// Where the helper works: the program it replaces, and the folder the download must be directly in.
pub struct Scene<'a> {
    pub program: &'a Path,
    pub folder: &'a Path,
}

/// What the helper trusts: the built-in keys, the running version, and this build's target.
pub struct Trust<'a> {
    pub keys: &'a [PublicKey],
    pub current: &'a Version,
    pub target: Target,
}

/// Starts a verified setup detached, so it keeps running after the helper ends, and returns its
/// process id. The real run uses the process API; tests record the call.
pub trait SetupLauncher {
    /// `temp` is the folder the setup must use for its temporary files.
    fn launch(&self, program: &Path, arguments: &[String], temp: &Path) -> io::Result<u32>;
}

/// The operations the helper uses. Tests inject fakes; the real run uses the file system, the
/// all-users record and the process API. The old program is moved aside (`.old`) and deleted by the
/// system at the next restart: the helper runs from that very file, and a self-delete from an
/// elevated process would run a copy from the user's Temp folder as administrator.
pub struct HelperPorts<'a> {
    pub ops: &'a dyn SwapOps,
    pub record: &'a dyn InstallRecord,
    pub setup: &'a dyn SetupLauncher,
}

/// Why the helper refused: the code for the app, and the detail for the log.
#[derive(Debug)]
struct Refusal {
    reason: HelperReason,
    detail: String,
}

impl Refusal {
    fn new(reason: HelperReason, detail: impl Into<String>) -> Self {
        Self { reason, detail: detail.into() }
    }
}

/// The program's folder, where everything the helper writes goes.
fn home<'a>(scene: &Scene<'a>) -> &'a Path {
    scene.program.parent().unwrap_or_else(|| Path::new(""))
}

/// Runs the job. Every stop writes its note in the program's folder, after the last run's was removed.
pub fn run_helper(download: &Path, scene: &Scene, trust: &Trust, ports: &HelperPorts) -> HelperExit {
    if let Err(error) = clear_note(home(scene)) {
        tracing::warn!(target: "reixa::update", %error, "the last run's note couldn't be removed");
    }
    match replace(download, scene, trust, ports) {
        Ok(None) => HelperExit::Done,
        Ok(Some(record_error)) => {
            note(scene, HelperReason::Record, &record_error);
            HelperExit::Swapped
        }
        Err(refusal) => {
            note(scene, refusal.reason, &refusal.detail);
            HelperExit::Failed
        }
    }
}

/// Writes the note; if that fails the exit code still says what happened, so the error is only
/// left for the log.
fn note(scene: &Scene, reason: HelperReason, detail: &str) {
    if let Err(error) = write_note(home(scene), reason, detail) {
        tracing::warn!(target: "reixa::update", %error, "the administrator's note couldn't be written");
    }
}

/// Checks the download, then swaps it in or starts it. `Ok(Some(text))` means the swap worked but the record didn't
/// update.
fn replace(download: &Path, scene: &Scene, trust: &Trust, ports: &HelperPorts) -> Result<Option<String>, Refusal> {
    let refused = |error: io::Error| Refusal::new(HelperReason::Refused, error.to_string());
    let download = vet::vet_download(download, scene.folder).map_err(refused)?;
    let text = vet::read_signature(&download, scene.folder)
        .map_err(|error| Refusal::new(HelperReason::Unsigned, error.to_string()))?;
    let (key, statement, form) = check_statement(&text, trust)?;
    let bytes = vet::read_download(&download, scene.folder, Limits::default().max_bytes).map_err(refused)?;
    check_bytes(&bytes, &text, &key, &statement.blake3)
        .map_err(|error| Refusal::new(HelperReason::Checksum, error.to_string()))?;
    match form {
        Form::Setup => launching::start_setup(&bytes, scene, ports, &statement.version).map(|()| None),
        Form::Portable => swap(&bytes, scene, ports, &statement),
    }
}

/// Puts the checked bytes in the program's place, and brings the all-users record to their version.
fn swap(bytes: &[u8], scene: &Scene, ports: &HelperPorts, statement: &Statement) -> Result<Option<String>, Refusal> {
    let failed = |error: io::Error| Refusal::new(HelperReason::ReplaceFailed, error.to_string());
    let checked = home(scene).join(CHECKED);
    write_checked(&checked, bytes).map_err(failed)?;
    let whole = |copy: &Path| copy_has_hash(copy, &statement.blake3);
    let swapped = swap_in(scene.program, &checked, ports.ops, &whole).map_err(failed);
    discard(&checked);
    // The old program is in use (this helper runs from it); the system removes it at the next restart.
    if let Err(error) = ports.ops.delete_at_restart(&swapped?) {
        tracing::warn!(target: "reixa::update", %error, "the old program stays until the next update");
    }
    let version = &statement.version;
    Ok(sync_registration(ports.record, home(scene), &|| Ok(version.clone())).err())
}

/// A portable file's checked bytes, on their way into the program's place.
const CHECKED: &str = "reixa.exe.checked";

/// Writes checked bytes into a file created fresh; one that couldn't be written whole is removed.
fn write_checked(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let written = create_fresh(path).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    written.inspect_err(|_| discard(path))
}

/// Removes a file of the helper's that is no longer needed. A failure is logged; the uninstaller takes what stays.
fn discard(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(target: "reixa::update", %error, "a file beside the program couldn't be removed"),
    }
}

/// The signature must be a trusted key's, and its statement must name this build's portable file or
/// setup for a version newer than this copy's. Returns the key, the statement, and which form it names.
fn check_statement(text: &str, trust: &Trust) -> Result<(PublicKey, Statement, Form), Refusal> {
    let signature: MinisignSignature =
        parse(text).map_err(|error| Refusal::new(HelperReason::Unsigned, error.to_string()))?;
    let (key, statement) = accept_signed(&signature, trust.keys).map_err(|error| match error {
        SignatureError::WrongStatement => Refusal::new(HelperReason::WrongStatement, error.to_string()),
        other => Refusal::new(HelperReason::Unsigned, other.to_string()),
    })?;
    let form = [Form::Portable, Form::Setup]
        .into_iter()
        .find(|form| statement.file == asset_name(&statement.version, trust.target, *form))
        .ok_or_else(|| Refusal::new(HelperReason::WrongStatement, "the statement names another file"))?;
    if statement.version <= *trust.current {
        return Err(Refusal::new(HelperReason::NotNewer, format!("version {} isn't newer", statement.version)));
    }
    Ok((key, statement, form))
}

/// The bytes must hash to the signed BLAKE3 and carry the signature over their BLAKE2b-512.
fn check_bytes(bytes: &[u8], text: &str, key: &PublicKey, blake3: &str) -> io::Result<()> {
    let invalid = |error: SignatureError| io::Error::new(io::ErrorKind::InvalidData, error.to_string());
    let digests = digest(bytes);
    has_blake3(&digests, blake3)?;
    accept_file(&parse(text).map_err(invalid)?, key, &digests.blake2b).map_err(invalid)
}

#[cfg(test)]
mod tests;
