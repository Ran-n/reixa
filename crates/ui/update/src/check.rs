/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.149686
+ Revised: 	2026/12/27 01:44:14.167916
*/

//! A check of the release sources: started on its own thread, its answer recorded, reported and
//! the next check planned. A failed check never removes an offer already known.

use std::sync::mpsc::{self, Receiver};
use std::thread;

use reixa_update::{Ended, ReleaseError, Status, Want, check, forge_sources};
use semver::Version;

use crate::events::tell;
use crate::rules::{CheckOrigin, Problem, is_stale};
use crate::services::Purpose;
use crate::state::{CheckRun, Event, Recorded};
use crate::updater::Updater;

const LOG: &str = "reixa::update";

/// The status when no source could be asked: every source is named with the same reason.
pub(crate) fn unanswered(error: ReleaseError) -> Status {
    Status::Failed(["GitHub", "GitLab"].map(|source| (source.to_owned(), error.clone())).to_vec())
}

impl Updater {
    /// Asks every source on the updater's own thread. Refused while a check, a download or the
    /// restart runs, so the answer the user sees is never replaced.
    pub fn check(&self, origin: CheckOrigin) {
        if !self.may_check() {
            return;
        }
        let asked = self.skipped_for(origin);
        match self.launch_check(asked.as_ref()) {
            Ok(events) => {
                self.core.state.borrow_mut().check = Some(CheckRun { origin, asked, events });
                self.show();
                self.keep_polling();
            }
            Err(status) => self.complete_check(origin, asked, status),
        }
    }

    /// The check's answer, from the poll: the check is no longer running.
    pub(crate) fn finish_check(&self, status: Status) {
        let run = self.core.state.borrow_mut().check.take();
        match run {
            Some(run) => self.complete_check(run.origin, run.asked, status),
            None => log::warn!(target: LOG, "a check's answer came with no check running"),
        }
    }

    /// The check's thread ended without its answer: every source is named as failed.
    pub(crate) fn check_lost(&self) {
        if self.core.state.borrow().check.is_some() {
            self.finish_check(unanswered(ReleaseError::Crashed));
        }
    }

    /// The skipped version a check is asked with: none for a check for newer data or while the app is
    /// locked, which ignore it, else the one the settings hold.
    fn skipped_for(&self, origin: CheckOrigin) -> Option<Version> {
        if origin == CheckOrigin::NewerData || self.core.state.borrow().locked {
            return None;
        }
        self.skipped_now()
    }

    /// The version the settings say is skipped now.
    fn skipped_now(&self) -> Option<Version> {
        self.core
            .settings
            .read(|settings| settings.skipped_version.as_deref().and_then(|text| Version::parse(text).ok()))
    }

    /// Starts the thread that asks the sources; the answer is then drained by the poll.
    fn launch_check(&self, asked: Option<&Version>) -> Result<Receiver<Event>, Status> {
        let services = &self.core.services;
        let http = (services.http_for)(Purpose::Check).map_err(|error| unanswered(ReleaseError::Http(error)))?;
        let sources = forge_sources(http, &services.sources);
        let want = Want { build: services.build, form: services.form };
        let current = services.current.clone();
        let skipped = asked.cloned();
        let (sender, receiver) = mpsc::channel();
        let spawned = thread::Builder::new().name("reixa-update".to_owned()).spawn(move || {
            let status = check(want, &current, skipped.as_ref(), &sources);
            tell(&sender, Event::Checked(status));
        });
        spawned.map(|_| receiver).map_err(|error| {
            log::error!(target: LOG, "the check couldn't be started: {error}");
            unanswered(ReleaseError::Crashed)
        })
    }

    /// Records an answer and plans the next check. A check whose skipped version changed while it
    /// ran is asked again, so a Skip or Stop skipping pressed meanwhile is respected, and so is a licence
    /// that came or went.
    fn complete_check(&self, origin: CheckOrigin, asked: Option<Version>, status: Status) {
        if is_stale(asked.as_ref(), self.skipped_for(origin).as_ref()) {
            log::info!(target: LOG, "the skipped version changed during the check; checking again");
            self.check(origin);
            return;
        }
        self.record(origin, status);
        self.after_work();
    }

    /// Stores the answer: the status line, the offer, when the check ended and a successful check's time.
    fn record(&self, origin: CheckOrigin, status: Status) {
        let now = self.now();
        let time = now.to_zoned_datetime(self.core.services.local.clone()).strftime("%H:%M").to_string();
        let failed = matches!(status, Status::Failed(_));
        let ended = if failed || matches!(status, Status::NoBuild(_)) { Ended::AskSoon } else { Ended::Answered };
        {
            let mut state = self.core.state.borrow_mut();
            match &status {
                Status::Available(offer) => state.offer = Some(offer.clone()),
                Status::Failed(_) => {}
                _ => state.offer = None,
            }
            state.last_ended = Some((now.as_second(), ended));
            set_check_problem(&mut state.problem, origin, &status);
            state.status = Some(Recorded { status, time });
        }
        if failed {
            log::warn!(target: LOG, "the check failed");
        } else {
            log::info!(target: LOG, "the check finished");
            self.core.save(|settings| settings.last_check = Some(now.as_second()));
        }
    }

    /// Plans the next check, runs a check for newer data that waited, and redraws.
    pub(crate) fn after_work(&self) {
        self.schedule();
        let pending = std::mem::take(&mut self.core.state.borrow_mut().newer_pending);
        if pending {
            self.newer_data();
        }
        self.show();
    }
}

/// The banner's check problem: the user's own check's failure shows until its ×; a success
/// clears one; an automatic failure only changes the Settings line.
fn set_check_problem(problem: &mut Option<Problem>, origin: CheckOrigin, status: &Status) {
    match (status, origin) {
        (Status::Failed(reasons), CheckOrigin::User) => *problem = Some(Problem::CheckFailed(reasons.clone())),
        (Status::Failed(_), _) => {}
        _ => {
            if matches!(problem, Some(Problem::CheckFailed(_))) {
                *problem = None;
            }
        }
    }
}
