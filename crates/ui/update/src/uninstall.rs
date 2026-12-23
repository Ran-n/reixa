/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:40:45.524849
+ Revised: 	2026/12/23 21:48:20.985553
*/

//! The old all-users copy, left beside a per-user copy: "Remove the old copy" runs its uninstaller
//! elevated (one prompt, silent) on its own thread, and the banner says what happened. × hides the
//! banner until the next start. The app offers this only for a per-user copy, never for a portable
//! copy or the all-users copy itself.

use std::path::Path;
use std::sync::mpsc;
use std::thread;

use reixa_update::elevation_declined;

use crate::events::tell;
use crate::rules::{OldCopyRemoval, Problem};
use crate::services::ElevatedRun;
use crate::state::{Event, UninstallRun};
use crate::updater::Updater;

const LOG: &str = "reixa::update";
/// The Inno Setup switches of a silent uninstall: no window, no question, no restart.
const UNINSTALL_ARGUMENTS: [&str; 3] = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];

impl Updater {
    /// Remove the old copy: its uninstaller runs on a thread, and the banner waits for its answer.
    pub fn remove_old_copy(&self) {
        let (old, busy) = {
            let state = self.core.state.borrow();
            (state.old_copy.clone(), state.uninstall.is_some())
        };
        let Some(old) = old.filter(|_| !busy) else { return };
        let (sender, receiver) = mpsc::channel();
        let run = self.core.services.run_elevated.clone();
        let spawned = thread::Builder::new()
            .name("reixa-update-uninstall".to_owned())
            .spawn(move || tell(&sender, Event::OldCopyRemoved(uninstall(&run, &old.uninstaller))));
        match spawned {
            Ok(_) => {
                self.core.state.borrow_mut().uninstall = Some(UninstallRun { events: receiver });
                self.keep_polling();
            }
            Err(error) => {
                log::error!(target: LOG, "the old copy's uninstaller couldn't be started: {error}");
                self.core.state.borrow_mut().problem = Some(Problem::OldCopyNotRemoved(OldCopyRemoval::Failed));
            }
        }
        self.show();
    }

    /// The uninstaller's answer: a removed copy is no longer offered; otherwise the banner says why.
    /// An answer that comes after the run already ended (the channel's end is read as a lost answer
    /// too) changes nothing.
    pub(crate) fn finish_removal(&self, result: Result<(), OldCopyRemoval>) {
        {
            let mut state = self.core.state.borrow_mut();
            if state.uninstall.take().is_none() {
                return;
            }
            match result {
                Ok(()) => {
                    log::info!(target: LOG, "the old all-users copy was removed");
                    state.old_copy = None;
                    state.problem = None;
                }
                Err(reason) => state.problem = Some(Problem::OldCopyNotRemoved(reason)),
            }
        }
        self.show();
    }

    /// ×, on the old-copy banner: hidden until the next start.
    pub fn dismiss_old_copy(&self) {
        self.core.state.borrow_mut().old_copy_hidden = true;
        self.show();
    }
}

/// Runs the uninstaller elevated and reads its exit code: 0 is removed; anything else failed, and a
/// declined prompt is its own answer. The error text is logged, never shown.
fn uninstall(run: &ElevatedRun, uninstaller: &Path) -> Result<(), OldCopyRemoval> {
    let arguments: Vec<String> = UNINSTALL_ARGUMENTS.iter().map(|argument| (*argument).to_owned()).collect();
    match run(uninstaller, &arguments) {
        Ok(0) => Ok(()),
        Ok(code) => {
            log::error!(target: LOG, "the old copy's uninstaller ended with code {code}");
            Err(OldCopyRemoval::Failed)
        }
        Err(error) if elevation_declined(&error) => Err(OldCopyRemoval::Declined),
        Err(error) => {
            log::error!(target: LOG, "the old copy's uninstaller couldn't run: {error}");
            Err(OldCopyRemoval::Failed)
        }
    }
}
