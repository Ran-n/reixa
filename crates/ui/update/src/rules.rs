/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.535242
+ Revised: 	2026/12/27 01:44:14.194704
*/

//! The updater's rules, as plain data and functions with no window, thread or timer, so every one
//! can be tested on its own: when a check or a download may start, what the banner shows, how long
//! quitting waits, and what a failed restart leaves in the settings for the next start.

use std::path::{Path, PathBuf};
use std::time::Duration;

use reixa_update::{Build, DownloadError, InstallError, Progress, ReleaseError};
use semver::Version;

/// How long quitting waits for a cancelled download's thread to stop.
pub const QUIT_WAIT: Duration = Duration::from_secs(5);
/// How long quitting waits while the verified program is being put in place: it can't be stopped,
/// and the elevated copy finishes by itself if the app goes.
pub const INSTALL_QUIT_WAIT: Duration = Duration::from_secs(60);
/// How often a worker's messages are looked at while it runs.
pub const POLL: Duration = Duration::from_millis(100);
/// How often the newer-data flag is looked at.
pub const NEWER_DATA_POLL: Duration = Duration::from_millis(500);

/// Inside a download: the bytes are still being fetched (Cancel works), or the program is being put
/// in place (Cancel doesn't apply).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Fetching,
    Installing,
}

/// Where the update stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Downloading {
        version: Version,
        progress: Option<Progress>,
        stage: Stage,
    },
    /// Put in place; it starts when the app closes. `page` is the release page, for a failed start.
    Installed {
        version: Version,
        page: String,
    },
}

/// Whether a worker of one kind is already running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Free,
    Taken,
}

/// Who asked for a check: only the user's own check shows its failure in the banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOrigin {
    User,
    Timer,
    /// A database from a newer version was met: checks at once, ignoring the skipped and the hidden
    /// version, and a failure only changes the Settings line.
    NewerData,
}

/// The "Check for updates automatically" switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoCheck {
    On,
    Off,
}

/// Whether the app shows only its licence page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    Open,
    Locked,
}

/// A failure the banner shows until its ×.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// The user's check: every source's reason, in order.
    CheckFailed(Vec<(String, ReleaseError)>),
    /// A download that was refused or failed.
    Download { version: Version, page: String, error: DownloadError },
    /// The verified program couldn't be put in place.
    Replace { version: Version, page: String, error: InstallError },
    /// An installer started on the way out stopped before it finished; `log` says why.
    SetupStopped { version: Version, log: PathBuf, page: String },
    /// The installer couldn't be started on the way out: nothing was installed.
    SetupNotStarted { version: Version, page: String },
    /// The program was put in place but couldn't be started as the app closed.
    RestartFailed,
    /// The old all-users copy's uninstaller didn't remove it.
    OldCopyNotRemoved(OldCopyRemoval),
}

/// Why removing the old all-users copy didn't happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldCopyRemoval {
    /// The user said no to the administrator prompt.
    Declined,
    /// The uninstaller ran and failed, or couldn't start.
    Failed,
}

/// What the banner shows, with the version or progress its sentence needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Hidden,
    Downloading(Version, Option<Progress>),
    Installing(Version),
    Installed(Version),
    Problem,
    Offer(Version),
    /// The old all-users copy's location; its × is handled in the state, not here.
    OldCopy(PathBuf),
    Updated(Version),
}

/// What the banner shows besides the phase; each is given only while it is to be shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notices<'a> {
    pub problem: Option<&'a Problem>,
    pub offer: Option<&'a Version>,
    pub old_copy: Option<&'a Path>,
    pub updated: Option<&'a Version>,
}

/// Whether a check may start: none is running, this copy checks at all, and nothing is downloading
/// or waiting for its restart (a download owns the updater until it ends).
pub fn may_start_check(slot: Slot, build: Build, phase: &Phase) -> bool {
    slot == Slot::Free && build != Build::Source && *phase == Phase::Idle
}

/// Whether an update may start a download: idle, and no download thread still stopping.
pub fn may_start_download(phase: &Phase, slot: Slot) -> bool {
    *phase == Phase::Idle && slot == Slot::Free
}

/// Cancel stops the download only while its bytes are still being fetched.
pub fn cancel_applies(phase: &Phase) -> bool {
    matches!(phase, Phase::Downloading { stage: Stage::Fetching, .. })
}

/// A check's answer was made with another skipped version than the one now in the settings: it is
/// asked again rather than shown.
pub fn is_stale(asked: Option<&Version>, now: Option<&Version>) -> bool {
    asked != now
}

/// How long quitting waits for the download's thread in this phase.
pub fn quit_wait(phase: &Phase) -> Duration {
    match phase {
        Phase::Downloading { stage: Stage::Installing, .. } => INSTALL_QUIT_WAIT,
        _ => QUIT_WAIT,
    }
}

/// The banner for the updater's state, most pressing first: the download or its install, the
/// restart waiting, a failure, the offer not hidden, the old all-users copy, then the update made
/// this run.
pub fn banner(phase: &Phase, notices: Notices) -> Shown {
    match phase {
        Phase::Downloading { version, stage: Stage::Installing, .. } => Shown::Installing(version.clone()),
        Phase::Downloading { version, progress, stage: Stage::Fetching } => {
            Shown::Downloading(version.clone(), *progress)
        }
        Phase::Installed { version, .. } => Shown::Installed(version.clone()),
        Phase::Idle if notices.problem.is_some() => Shown::Problem,
        Phase::Idle => match (notices.offer, notices.old_copy, notices.updated) {
            (Some(version), _, _) => Shown::Offer(version.clone()),
            (None, Some(location), _) => Shown::OldCopy(location.to_owned()),
            (None, None, Some(version)) => Shown::Updated(version.clone()),
            (None, None, None) => Shown::Hidden,
        },
    }
}

/// The text a failed restart leaves in the settings (`update_failed`): a code, read back by
/// [`read_failure`] at the next start. `setup` is the version and page of an installer that never
/// started (nothing was installed); `None` is a program put in place that didn't reopen.
pub fn stored_failure(setup: Option<(&Version, &str)>) -> String {
    match setup {
        Some((version, page)) => format!("setup {version} {page}"),
        None => "restart".to_owned(),
    }
}

/// The problem a stored code stands for; `None` for anything else, which is dropped.
pub fn read_failure(text: &str) -> Option<Problem> {
    let mut parts = text.split_whitespace();
    match (parts.next()?, parts.next(), parts.next()) {
        ("restart", None, None) => Some(Problem::RestartFailed),
        ("setup", Some(version), Some(page)) => {
            let version = Version::parse(version).ok()?;
            Some(Problem::SetupNotStarted { version, page: page.to_owned() })
        }
        _ => None,
    }
}
