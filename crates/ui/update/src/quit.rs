/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.459789
+ Revised: 	2026/12/24 18:42:01.479542
*/

//! Quitting: the download is cancelled and waited for, and an installed update is started after the
//! app has closed. The app takes the plan from `Updater::quit` and calls `finish` once its event loop
//! has ended.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use reixa_update::Replacer;
use semver::Version;

use crate::rules::{Phase, quit_wait, stored_failure};
use crate::settings::{Settings, SharedSettings};
use crate::updater::Updater;

const LOG: &str = "reixa::update";
const STEP: Duration = Duration::from_millis(20);

/// What the app must do once its window has closed.
pub struct QuitPlan {
    thread: Option<JoinHandle<()>>,
    wait: Duration,
    installed: Arc<AtomicBool>,
    /// the phase at quit was "installed": start the new program
    relaunch: bool,
    /// the version and release page of the update, for a restart that fails
    pending: Option<(Version, String)>,
    replacer: Arc<dyn Replacer>,
    program: PathBuf,
    settings: SharedSettings,
}

/// What `finish` did about the restart.
#[derive(Debug)]
pub enum Restart {
    /// No update was put in place: nothing to start.
    NotNeeded,
    /// The new program (or its installer) was started.
    Started,
    /// It couldn't be started; the reason is logged and the next start says so.
    Failed(String),
}

impl Updater {
    /// Called as the app quits: no timer runs on, a download is cancelled (its file deleted) and
    /// the plan says what to wait for and what to start.
    pub fn quit(&self) -> QuitPlan {
        let plan = {
            let mut state = self.core.state.borrow_mut();
            state.generation += 1;
            state.cancel.store(true, Ordering::SeqCst);
            let relaunch = matches!(state.phase, Phase::Installed { .. });
            let pending = match &state.phase {
                Phase::Installed { version, page } => Some((version.clone(), page.clone())),
                _ => state.download.as_ref().map(|run| (run.version.clone(), run.page.clone())),
            };
            QuitPlan {
                thread: state.download.as_mut().and_then(|run| run.thread.take()),
                wait: quit_wait(&state.phase),
                installed: state.installed.clone(),
                relaunch,
                pending,
                replacer: self.core.services.replacer.clone(),
                program: self.core.services.program.clone(),
                settings: self.core.settings.clone(),
            }
        };
        *self.core.timers.borrow_mut() = crate::state::Timers::default();
        plan
    }
}

impl QuitPlan {
    /// Once the event loop has ended: waits for the download's thread (at most the plan's wait),
    /// then starts the installed update if there is one, with the `arguments` that bring it back as it was.
    pub fn finish(mut self, arguments: &[String]) -> Restart {
        self.wait_for_thread();
        if !(self.relaunch || self.installed.load(Ordering::SeqCst)) {
            return Restart::NotNeeded;
        }
        match self.replacer.restart(&self.program, arguments) {
            Ok(()) => {
                log::info!(target: LOG, "started the updated program");
                Restart::Started
            }
            Err(error) => self.restart_failed(&error, arguments),
        }
    }

    /// Waits for the download thread, up to the plan's wait; a thread still running then is logged.
    fn wait_for_thread(&mut self) {
        let Some(handle) = self.thread.take() else { return };
        let deadline = Instant::now() + self.wait;
        while !handle.is_finished() && Instant::now() < deadline {
            std::thread::sleep(STEP);
        }
        if !handle.is_finished() {
            log::warn!(target: LOG, "the download didn't stop within {:?} of quitting", self.wait);
        }
        if self.installed.load(Ordering::SeqCst) {
            log::info!(target: LOG, "the update finished installing while quitting");
            self.relaunch = true;
        }
    }

    /// A start that failed: the next start says so. An installer that never started installed
    /// nothing, so its own sentence says that, and this copy opens again: the user may only have said no
    /// to the administrator prompt.
    fn restart_failed(&self, error: &std::io::Error, arguments: &[String]) -> Restart {
        log::error!(target: LOG, "the updated program couldn't be started: {error}");
        let stored = match (&self.pending, self.replacer.installs_on_restart()) {
            (Some((version, page)), true) => stored_failure(Some((version, page))),
            _ => stored_failure(None),
        };
        self.save_failure(stored);
        if self.replacer.installs_on_restart()
            && let Err(error) = self.replacer.reopen(&self.program, arguments)
        {
            log::error!(target: LOG, "this copy couldn't be opened again: {error}");
        }
        Restart::Failed(error.to_string())
    }

    fn save_failure(&self, stored: String) {
        let saved = self.settings.change(|settings: &mut Settings| settings.update_failed = Some(stored));
        if let Err(error) = saved {
            log::error!(target: LOG, "the failed restart couldn't be noted for the next start: {error}");
        }
    }
}
