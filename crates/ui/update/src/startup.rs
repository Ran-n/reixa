/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.776538
+ Revised: 	2026/12/23 21:48:20.656764
*/

//! What the start of a run says: "Updated to …" once after an update, a restart that didn't reopen
//! the app, and an installer that stopped part-way on the way out (its note read by the app).

use reixa_update::PendingSetup;
use semver::Version;

use crate::rules::{Problem, read_failure};
use crate::updater::Updater;

/// The version this run is, when the last run was an older one.
fn updated_since(last_run: Option<&str>, current: &Version) -> Option<Version> {
    let last = Version::parse(last_run?).ok()?;
    (last < *current).then(|| current.clone())
}

/// The problem an installer that stopped on the way out leaves for the banner.
fn setup_stopped(pending: &PendingSetup) -> Problem {
    Problem::SetupStopped { version: pending.version.clone(), log: pending.log.clone(), page: pending.page.clone() }
}

/// Reads what the last run left, then records this run as the last one. Each stored failure is
/// shown once: the setup's note, else the stored restart failure.
pub(crate) fn apply(updater: &Updater) {
    let core = &updater.core;
    let current = core.services.current.clone();
    let (last_run, failure) = core.settings.read(|s| (s.last_run_version.clone(), s.update_failed.clone()));
    let problem =
        core.services.failed_setup.as_ref().map(setup_stopped).or_else(|| failure.as_deref().and_then(read_failure));
    {
        let mut state = core.state.borrow_mut();
        state.updated = updated_since(last_run.as_deref(), &current);
        state.problem = problem;
    }
    core.save(|settings| {
        settings.last_run_version = Some(current.to_string());
        settings.update_failed = None;
    });
}
