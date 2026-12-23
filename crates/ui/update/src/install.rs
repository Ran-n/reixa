/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.306271
+ Revised: 	2026/12/23 21:48:19.802956
*/

//! "Update and restart": the verified download and its put-in-place on the download's own thread,
//! the progress and the outcome on the UI thread. Cancel stops a download that is still fetching;
//! once the program is being replaced, nothing stops it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use reixa_network::HttpClient;
use reixa_update::signature::PublicKey;
use reixa_update::{
    DownloadError, DownloadJob, InstallError, Limits, Offer, Progress, Replacer, VerifiedFile, Watch, download, install,
};

use crate::events::tell;
use crate::rules::{Phase, Problem, Slot, Stage, cancel_applies, may_start_download};
use crate::services::Purpose;
use crate::state::{DownloadRun, Event, Failure};
use crate::updater::Updater;

const LOG: &str = "reixa::update";

/// What the download thread needs, moved onto it.
struct Fetch {
    http: Arc<dyn HttpClient>,
    offer: Box<Offer>,
    keys: Vec<PublicKey>,
    folder: PathBuf,
    replacer: Arc<dyn Replacer>,
    cancel: Arc<AtomicBool>,
    installed: Arc<AtomicBool>,
}

impl Updater {
    /// Update and restart: downloads the offered program on its own thread, verifies it, puts it in
    /// place, and then closes the window for the restart.
    pub fn update_and_restart(&self) {
        let Some(offer) = self.core.state.borrow().offer.clone() else { return };
        let slot = if self.core.state.borrow().download.is_some() { Slot::Taken } else { Slot::Free };
        if !may_start_download(&self.phase(), slot) {
            return;
        }
        let (version, page) = (offer.release.version.clone(), offer.release.page.clone());
        let services = &self.core.services;
        let http = match (services.http_for)(Purpose::Download) {
            Ok(http) => http,
            Err(error) => return self.download_failed(version, page, Failure::Download(DownloadError::Http(error))),
        };
        let fetch = Fetch {
            http,
            offer,
            keys: services.keys.clone(),
            folder: services.download_folder.clone(),
            replacer: services.replacer.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            installed: Arc::new(AtomicBool::new(false)),
        };
        self.start_download(fetch, version, page);
    }

    /// Starts the download's thread and shows it; a thread that can't start is a failed download.
    fn start_download(&self, fetch: Fetch, version: semver::Version, page: String) {
        let (sender, receiver) = mpsc::channel();
        let (cancel, installed) = (fetch.cancel.clone(), fetch.installed.clone());
        let spawned = thread::Builder::new()
            .name("reixa-update-download".to_owned())
            .spawn(move || run_download(&fetch, &sender));
        match spawned {
            Ok(handle) => {
                let mut state = self.core.state.borrow_mut();
                state.cancel = cancel;
                state.installed = installed;
                state.problem = None;
                state.phase = Phase::Downloading { version: version.clone(), progress: None, stage: Stage::Fetching };
                state.download = Some(DownloadRun { version, page, events: receiver, thread: Some(handle) });
                drop(state);
                self.show();
                self.keep_polling();
            }
            Err(error) => {
                log::error!(target: LOG, "the download couldn't be started: {error}");
                let failure = Failure::Download(DownloadError::Disk(error.to_string()));
                self.download_failed(version, page, failure);
            }
        }
    }

    /// Cancel: the download stops at its next chunk and its file is deleted; ignored once the
    /// program is being put in place.
    pub fn cancel(&self) {
        let state = self.core.state.borrow();
        if cancel_applies(&state.phase) {
            log::info!(target: LOG, "cancelling the download");
            state.cancel.store(true, Ordering::SeqCst);
        }
        drop(state);
        self.show();
    }

    /// A progress report from the download thread, once per whole percent.
    pub(crate) fn progress(&self, step: Progress) {
        if let Phase::Downloading { progress, .. } = &mut self.core.state.borrow_mut().phase {
            *progress = Some(step);
        }
        self.show();
    }

    /// The bytes are verified and the program is being put in place: Cancel no longer applies.
    pub(crate) fn installing(&self) {
        if let Phase::Downloading { progress, stage, .. } = &mut self.core.state.borrow_mut().phase {
            *stage = Stage::Installing;
            *progress = None;
        }
        self.show();
    }

    /// The download thread's outcome, from the poll.
    pub(crate) fn finish_download(&self, result: Result<(), Failure>) {
        let run = self.core.state.borrow_mut().download.take();
        let Some(run) = run else {
            log::warn!(target: LOG, "a download's outcome came with no download running");
            return;
        };
        match result {
            Ok(()) => self.downloaded(run.version, run.page),
            Err(failure) => self.download_failed(run.version, run.page, failure),
        }
        self.after_work();
    }

    /// The download thread ended without its last word: after a finished put-in-place that is a
    /// success, otherwise an interrupted download.
    pub(crate) fn download_lost(&self) {
        let installed = {
            let state = self.core.state.borrow();
            if state.download.is_none() {
                return;
            }
            state.installed.load(Ordering::SeqCst)
        };
        log::error!(target: LOG, "the download thread stopped unexpectedly");
        let result = if installed { Ok(()) } else { Err(Failure::Download(DownloadError::Interrupted)) };
        self.finish_download(result);
    }

    /// The program is in place: it starts when the app closes, which is asked for now.
    fn downloaded(&self, version: semver::Version, page: String) {
        log::info!(target: LOG, "{version} is installed; closing for the restart");
        self.core.state.borrow_mut().phase = Phase::Installed { version, page };
        self.show();
        (self.core.services.request_close)();
    }

    /// The download or the put-in-place failed: the problem shows, unless the user cancelled.
    fn download_failed(&self, version: semver::Version, page: String, failure: Failure) {
        let problem = match failure {
            Failure::Download(DownloadError::Cancelled) | Failure::Install(InstallError::Cancelled) => None,
            Failure::Download(error) => {
                log::warn!(target: LOG, "the download failed: {error}");
                Some(Problem::Download { version, page, error })
            }
            Failure::Install(error) => {
                log::error!(target: LOG, "the program couldn't be replaced: {error}");
                Some(Problem::Replace { version, page, error })
            }
        };
        {
            let mut state = self.core.state.borrow_mut();
            state.phase = Phase::Idle;
            state.problem = problem;
        }
        self.show();
    }
}

/// The download thread: fetch and verify, then put the program in place; its outcome is its last word.
fn run_download(fetch: &Fetch, sender: &mpsc::Sender<Event>) {
    let mut report = |step: Progress| tell(sender, Event::Progress(step));
    let job = DownloadJob { http: &*fetch.http, offer: &fetch.offer, keys: &fetch.keys, folder: &fetch.folder };
    let watch = Watch { limits: Limits::default(), cancel: &fetch.cancel };
    let result = match download(job, watch, &mut report) {
        Ok(file) => {
            tell(sender, Event::Installing);
            put_in_place(file, fetch)
        }
        Err(error) => Err(Failure::Download(error)),
    };
    tell(sender, Event::Done(result));
}

/// Puts the verified file in place, then records that it did.
fn put_in_place(file: VerifiedFile, fetch: &Fetch) -> Result<(), Failure> {
    install(file, &*fetch.replacer, &fetch.cancel).map_err(Failure::Install)?;
    fetch.installed.store(true, Ordering::SeqCst);
    Ok(())
}
