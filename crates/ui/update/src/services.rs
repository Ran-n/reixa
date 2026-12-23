/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.690223
+ Revised: 	2026/12/23 21:48:20.680216
*/

//! What the app supplies to the updater: the concrete ports (HTTP, the release sources, the keys,
//! the replacement, the clock), this copy's build, and what to do when the window must close.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use reixa_network::{HttpClient, HttpError};
use reixa_update::signature::PublicKey;
use reixa_update::{Build, Form, PendingSetup, Replacer, SourceUrls};
use semver::Version;

/// Runs a program elevated (one prompt) with its arguments, and returns its exit code.
pub type ElevatedRun = Arc<dyn Fn(&Path, &[String]) -> io::Result<u32> + Send + Sync>;

/// An all-users copy a per-user copy left behind in another folder: where it is, and its uninstaller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldCopy {
    pub location: PathBuf,
    pub uninstaller: PathBuf,
}

/// What a client is for: a check is short; a download may take up to its own limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Check,
    Download,
}

/// Gives the time it is.
pub type Now = Arc<dyn Fn() -> Timestamp>;

/// Builds the HTTP client for a purpose, each with its own time limit.
pub type HttpFactory = Arc<dyn Fn(Purpose) -> Result<Arc<dyn HttpClient>, HttpError> + Send + Sync>;

/// The flag a place that meets a database from a newer version raises; the updater polls it, so
/// every such place is covered by the one check.
pub type NewerData = Arc<AtomicBool>;

/// Everything the updater works through. The app builds it once, before `wire`.
#[derive(Clone)]
pub struct UpdateServices {
    pub http_for: HttpFactory,
    pub sources: SourceUrls,
    /// The release keys this build trusts, signing key first.
    pub keys: Vec<PublicKey>,
    pub build: Build,
    /// What this copy updates from: the setup when the installer put it in place, else the program.
    pub form: Form,
    pub current: Version,
    pub download_folder: PathBuf,
    /// Puts a verified download in place: the program's own swap, or the installer's kept copy.
    pub replacer: Arc<dyn Replacer>,
    /// The running program's path, read before any swap; what a restart starts.
    pub program: PathBuf,
    /// Off under the UI test driver, so a test never checks on its own.
    pub automatic_checks: bool,
    pub newer_data: NewerData,
    /// The installer an earlier run started on its way out, which stopped before it finished.
    pub failed_setup: Option<PendingSetup>,
    /// Where "now" comes from; tests fix it.
    pub clock: Now,
    /// The computer's time zone, for the "checked at" times.
    pub local: TimeZone,
    /// Closes the window the way every quit does (the event loop ends and the app's quit path runs).
    pub request_close: Rc<dyn Fn()>,
    /// The all-users copy left behind beside this per-user copy, when there is one to offer removing.
    pub old_copy: Option<OldCopy>,
    /// Runs the old copy's uninstaller elevated; the prompt is the user's.
    pub run_elevated: ElevatedRun,
}
