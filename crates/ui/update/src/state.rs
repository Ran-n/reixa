/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.848822
+ Revised: 	2026/12/27 01:44:14.278529
*/

//! The updater's state, held by the window's updater: the last check, the offer, the workers
//! and their events, and the timers. Only the UI thread touches it; a worker thread sends
//! [`Event`]s, which the UI drains.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;

use reixa_ui_shared::ReixaWindow;
use reixa_ui_texts::not_saved;
use reixa_update::{DownloadError, Ended, InstallError, Offer, Progress, Status};
use semver::Version;

use crate::rules::{CheckOrigin, OldCopyRemoval, Phase, Problem};
use crate::services::{OldCopy, UpdateServices};
use crate::settings::{Settings, SharedSettings};

/// The window's updater: fixed inputs in `services`, the mutable part behind cells.
pub(crate) struct Core {
    pub(crate) window: slint::Weak<ReixaWindow>,
    pub(crate) settings: SharedSettings,
    pub(crate) services: UpdateServices,
    pub(crate) state: RefCell<State>,
    pub(crate) timers: RefCell<Timers>,
}

/// What the updater remembers while the window is open.
pub(crate) struct State {
    /// the last check's answer and the time it ended, as the Settings line shows it
    pub(crate) status: Option<Recorded>,
    /// the newer version on offer; a failed check never removes it
    pub(crate) offer: Option<Box<Offer>>,
    pub(crate) problem: Option<Problem>,
    /// × hid the offer for this version until the next start or another version
    pub(crate) dismissed: Option<Version>,
    /// the version this run was updated to, said once until its ×
    pub(crate) updated: Option<Version>,
    pub(crate) phase: Phase,
    pub(crate) check: Option<CheckRun>,
    pub(crate) download: Option<DownloadRun>,
    /// set by Cancel or quit; the download stops at its next chunk
    pub(crate) cancel: Arc<AtomicBool>,
    /// set by the download's thread once the program is in place
    pub(crate) installed: Arc<AtomicBool>,
    /// counts schedule changes, so a timer from before one does nothing
    pub(crate) generation: u64,
    /// when this run's last check ended, in seconds since the epoch, and how
    pub(crate) last_ended: Option<(i64, Ended)>,
    /// no automatic check before this (start-up plus a moment)
    pub(crate) earliest: i64,
    /// only the licence page can be reached, not Settings: checks run whatever the switch says, and a skipped version is
    /// offered, because there is no other way to update from there
    pub(crate) locked: bool,
    /// a newer-data check was asked for while busy: it runs once free
    pub(crate) newer_pending: bool,
    /// the old all-users copy to offer removing; cleared once it is gone
    pub(crate) old_copy: Option<OldCopy>,
    /// × hid the old-copy banner until the next start
    pub(crate) old_copy_hidden: bool,
    /// the old copy's uninstaller, on its own thread
    pub(crate) uninstall: Option<UninstallRun>,
}

/// The old copy's uninstaller on its thread.
pub(crate) struct UninstallRun {
    pub(crate) events: Receiver<Event>,
}

/// A check's answer with the time it ended ("14:02", local time).
pub(crate) struct Recorded {
    pub(crate) status: Status,
    pub(crate) time: String,
}

/// A check on its thread.
pub(crate) struct CheckRun {
    pub(crate) origin: CheckOrigin,
    /// the skipped version the check was asked with
    pub(crate) asked: Option<Version>,
    pub(crate) events: Receiver<Event>,
}

/// A download on its thread, which also puts the program in place.
pub(crate) struct DownloadRun {
    pub(crate) version: Version,
    pub(crate) page: String,
    pub(crate) events: Receiver<Event>,
    /// taken at quit, so the app can wait for the thread
    pub(crate) thread: Option<JoinHandle<()>>,
}

/// What a worker thread reports to the UI.
pub(crate) enum Event {
    Checked(Status),
    Progress(Progress),
    /// the bytes are verified and the program is being put in place
    Installing,
    Done(Result<(), Failure>),
    /// the check's thread ended without its answer
    CheckLost,
    /// the download's thread ended without its last word
    DownloadLost,
    /// the old copy's uninstaller finished: removed, or why it wasn't
    OldCopyRemoved(Result<(), OldCopyRemoval>),
}

/// Why a download didn't finish.
pub(crate) enum Failure {
    Download(DownloadError),
    Install(InstallError),
}

/// The timers the updater runs: the next automatic check, the newer-data watch and the poll of the
/// workers' events. Dropping one stops it.
#[derive(Default)]
pub(crate) struct Timers {
    pub(crate) schedule: Option<slint::Timer>,
    pub(crate) newer: Option<slint::Timer>,
    pub(crate) poll: Option<slint::Timer>,
}

impl Core {
    pub(crate) fn new(window: slint::Weak<ReixaWindow>, settings: SharedSettings, services: UpdateServices) -> Self {
        let old_copy = services.old_copy.clone();
        let state = State {
            status: None,
            offer: None,
            problem: None,
            dismissed: None,
            updated: None,
            phase: Phase::Idle,
            check: None,
            download: None,
            cancel: Arc::new(AtomicBool::new(false)),
            installed: Arc::new(AtomicBool::new(false)),
            generation: 0,
            last_ended: None,
            earliest: 0,
            locked: false,
            newer_pending: false,
            old_copy,
            old_copy_hidden: false,
            uninstall: None,
        };
        Self { window, settings, services, state: RefCell::new(state), timers: RefCell::default() }
    }

    /// Changes the settings and saves them. A failed save is logged by the settings and shown on
    /// the message line, so the user is told.
    pub(crate) fn save(&self, edit: impl FnOnce(&mut Settings)) {
        if self.settings.change(edit).is_err()
            && let Some(window) = self.window.upgrade()
        {
            window.set_message(not_saved(self.settings.language()).into());
        }
    }
}
