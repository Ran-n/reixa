/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.821863
+ Revised: 	2026/12/23 21:47:59.300994
*/

//! The administrator's half of an update: `reixa --replace-installed <download>`. It runs
//! before any window, log file or single-instance lock, logs to the terminal only, and reports by
//! exit code (the app that started it reads the note the helper leaves beside the download).
//!
//! Trust comes from the signature, never from the arguments. The only argument is the download,
//! which must be an ordinary file named as a download, directly in a folder that is not a link. Its
//! `<download>.minisig` must be signed by a built-in release key, and its trusted comment must name
//! this build's portable file or setup for a version newer than this copy's. A portable file is
//! copied beside the program, checked (BLAKE3 against the signed hash, BLAKE2b-512 against the
//! signature), and swapped in; nothing here runs it. A setup is copied into the program's folder,
//! checked the same way, and started detached with the installer's own switches; the helper does
//! not wait for it, since the setup waits for the closing copy, which ends only after this helper.

use std::io;
use std::path::Path;

use reixa_desktop::{SwapOps, swap_in};
use semver::Version;

use crate::install::elevation::{EXIT_DONE, EXIT_FAILED, EXIT_SWAPPED};
use crate::install::reason::{HelperReason, write_note};
use crate::install::replacing::has_blake3;
use crate::registration::{InstallRecord, sync_registration};
use crate::signature::hashes::digest_file;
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
    fn launch(&self, program: &Path, arguments: &[String]) -> io::Result<u32>;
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

/// A signature the helper has checked: its text, the key that signed it, and the statement it signed.
struct Signed<'a> {
    text: &'a str,
    key: &'a PublicKey,
    statement: &'a Statement,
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

/// Runs the job. A refused download is left alone and gets no note (its path is not trusted).
/// Every other stop writes its note beside the download.
pub fn run_helper(download: &Path, scene: &Scene, trust: &Trust, ports: &HelperPorts) -> HelperExit {
    // No note for a refused path: writing beside it would be writing where the caller chose.
    let download = match vet::vet_download(download, scene.folder) {
        Ok(download) => download,
        Err(error) => {
            tracing::warn!(target: "reixa::update", %error, "the download was refused before any check");
            return HelperExit::Failed;
        }
    };
    match replace(&download, scene, trust, ports) {
        Ok(None) => HelperExit::Done,
        Ok(Some(record_error)) => {
            note(&download, HelperReason::Record, &record_error);
            HelperExit::Swapped
        }
        Err(refusal) => {
            note(&download, refusal.reason, &refusal.detail);
            HelperExit::Failed
        }
    }
}

/// Writes the note; if that fails the exit code still says what happened, so the error is only
/// left for the log.
fn note(download: &Path, reason: HelperReason, detail: &str) {
    if let Err(error) = write_note(download, reason, detail) {
        tracing::warn!(target: "reixa::update", %error, "the administrator's note couldn't be written");
    }
}

/// Checks and swaps. `Ok(Some(text))` means the swap worked but the record didn't update.
fn replace(download: &Path, scene: &Scene, trust: &Trust, ports: &HelperPorts) -> Result<Option<String>, Refusal> {
    let folder = scene.folder;
    let text = vet::read_signature(download, folder)
        .map_err(|error| Refusal::new(HelperReason::Unsigned, error.to_string()))?;
    let (key, statement, form) = check_statement(&text, trust)?;
    if form == Form::Setup {
        let signed = Signed { text: &text, key: &key, statement: &statement };
        launching::start_setup(download, scene, ports, &signed)?;
        return Ok(None);
    }
    let verify = |copy: &Path| check_copy(copy, &text, &key, &statement.blake3);
    let aside = swap_in(scene.program, download, ports.ops, &verify).map_err(swap_refusal)?;
    // The old program is in use (this helper runs from it); the system removes it at the next restart.
    if let Err(error) = ports.ops.delete_at_restart(&aside) {
        tracing::warn!(target: "reixa::update", %error, "the old program stays until the next update");
    }
    let version = statement.version;
    let program_folder = scene.program.parent().unwrap_or_else(|| Path::new(""));
    Ok(sync_registration(ports.record, program_folder, &|| Ok(version.clone())).err())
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

/// The copy beside the program (or the setup's copy) must hash to the signed BLAKE3 and carry the
/// signature over its BLAKE2b-512. A failed check is `InvalidData`, which [`swap_refusal`] reads as a
/// checksum refusal.
fn check_copy(copy: &Path, text: &str, key: &PublicKey, blake3: &str) -> io::Result<()> {
    let signature = parse(text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    let digests = digest_file(copy)?;
    has_blake3(&digests, blake3)?;
    accept_file(&signature, key, &digests.blake2b)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

fn swap_refusal(error: io::Error) -> Refusal {
    let reason = match error.kind() {
        io::ErrorKind::InvalidData => HelperReason::Checksum,
        _ => HelperReason::ReplaceFailed,
    };
    Refusal::new(reason, error.to_string())
}

#[cfg(test)]
mod tests;
