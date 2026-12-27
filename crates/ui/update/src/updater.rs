/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.937758
+ Revised: 	2026/12/27 01:44:14.313446
*/

//! The updater in the window: `wire` makes it, `start` begins its schedule, and the calls below are
//! the ones the app and the tests make. Every state change ends in `show`, which redraws the
//! banner and Settings › Updates.

use std::rc::Rc;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use reixa_ui_shared::ReixaWindow;
use reixa_update::Build;
use semver::Version;
use slint::ComponentHandle;

use crate::rules::{AutoCheck, CheckOrigin, Lock, POLL, Phase, Problem, Slot, may_start_check};
use crate::services::UpdateServices;
use crate::settings::SharedSettings;
use crate::state::Core;
use crate::wiring;

/// The window's updater. Cheap to clone; every clone is the same updater.
#[derive(Clone)]
pub struct Updater {
    pub(crate) core: Rc<Core>,
}

/// Makes the updater for `window`: its callbacks are wired, and its banner and Settings lines show
/// what is known so far. Nothing is checked until [`Updater::start`].
pub fn wire(window: &ReixaWindow, settings: &SharedSettings, services: UpdateServices) -> Updater {
    let core = Rc::new(Core::new(window.as_weak(), settings.clone(), services));
    let updater = Updater { core };
    wiring::connect(window, &updater);
    updater.show();
    updater
}

impl Updater {
    /// Starts the schedule: the first automatic check in a moment, and the watch for newer data. Also says "Updated to …" once
    /// after an update, and what a failed restart or a stopped installer left behind.
    pub fn start(&self) {
        crate::startup::apply(self);
        let now = self.now().as_second();
        let earliest = now.saturating_add(i64::try_from(reixa_update::FIRST_CHECK_DELAY.as_secs()).unwrap_or(2));
        self.core.state.borrow_mut().earliest = earliest;
        self.schedule();
        self.watch_newer_data();
        self.show();
    }

    /// A database from a newer version was met: checks at once, whatever the automatic setting and
    /// the skipped or hidden version. Asked for while a check or a download runs, it waits for them.
    pub fn newer_data(&self) {
        if self.core.services.build == Build::Source {
            return;
        }
        if !self.may_check() {
            self.core.state.borrow_mut().newer_pending = true;
            return;
        }
        self.core.state.borrow_mut().dismissed = None;
        self.check(CheckOrigin::NewerData);
    }

    /// Whether only the licence page can be reached. A change plans a check for now, because what counts as an offer
    /// changes with it.
    pub fn set_locked(&self, lock: Lock) {
        {
            let mut state = self.core.state.borrow_mut();
            let locked = lock == Lock::Locked;
            if state.locked == locked {
                return;
            }
            state.locked = locked;
            state.last_ended = None;
        }
        self.schedule();
    }

    /// Redraws every update text, after a change of language.
    pub fn reword(&self) {
        self.show();
    }

    /// Settings › About's line: the running version and which build it is, in the current language.
    pub fn version_line(&self) -> String {
        let target = match self.core.services.build {
            Build::Release(target) => Some(target.key()),
            Build::Source => None,
        };
        reixa_ui_texts::update::version_line(self.core.settings.language(), &self.running_version(), target)
    }

    /// Whether a check is running.
    pub fn is_checking(&self) -> bool {
        self.core.state.borrow().check.is_some()
    }

    /// Where the update stands.
    pub fn phase(&self) -> Phase {
        self.core.state.borrow().phase.clone()
    }

    /// The newer version on offer, if any.
    pub fn offer_version(&self) -> Option<Version> {
        self.core.state.borrow().offer.as_ref().map(|offer| offer.release.version.clone())
    }

    /// The failure the banner shows until its ×, if any.
    pub fn problem(&self) -> Option<Problem> {
        self.core.state.borrow().problem.clone()
    }

    /// Waits, up to `limit`, for a running check, download or old-copy removal and applies what it
    /// says. For the tests, which have no event loop to run the poll on; the app never calls it.
    pub fn wait_for_work(&self, limit: Duration) {
        let deadline = Instant::now() + limit;
        loop {
            self.pump();
            let busy = {
                let state = self.core.state.borrow();
                state.check.is_some() || state.download.is_some() || state.uninstall.is_some()
            };
            if !busy || Instant::now() >= deadline {
                return;
            }
            std::thread::sleep(POLL / 10);
        }
    }

    /// Runs an automatic check now, as its timer would, with a failure only shown in the Settings
    /// line. For the tests, which have no event loop for the timer to fire on.
    pub fn check_automatically_now(&self) {
        self.check(CheckOrigin::Timer);
    }

    /// Settings › Updates' switch: saved, the schedule planned again.
    pub fn set_automatic(&self, choice: AutoCheck) {
        let on = choice == AutoCheck::On;
        self.core.save(|settings| settings.check_automatically = on);
        self.schedule();
        self.show();
    }

    /// Stops skipping the skipped version, and checks at once.
    pub fn stop_skipping(&self) {
        self.core.save(|settings| settings.skipped_version = None);
        let mut state = self.core.state.borrow_mut();
        if matches!(state.status.as_ref().map(|recorded| &recorded.status), Some(reixa_update::Status::Skipped(_))) {
            state.status = None;
        }
        drop(state);
        self.check(CheckOrigin::User);
        self.show();
    }

    /// Closes the window the way every quit does, when the installed update is waiting for it.
    pub fn restart_now(&self) {
        if matches!(self.phase(), Phase::Installed { .. }) {
            (self.core.services.request_close)();
        }
    }

    /// The running version.
    pub(crate) fn running_version(&self) -> String {
        self.core.services.current.to_string()
    }

    pub(crate) fn now(&self) -> Timestamp {
        (self.core.services.clock)()
    }

    pub(crate) fn show(&self) {
        self.redraw();
    }

    /// Whether a check may start right now: none running, this copy checks, nothing downloading.
    pub(crate) fn may_check(&self) -> bool {
        let state = self.core.state.borrow();
        let slot = if state.check.is_some() { Slot::Taken } else { Slot::Free };
        may_start_check(slot, self.core.services.build, &state.phase)
    }
}
