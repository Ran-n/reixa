/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.022141
+ Revised: 	2026/12/23 21:48:21.664311
*/

//! What the banner and Settings › Updates show, as the updater stands, in the current language.
//! Every change ends in `show`, which sets the Settings lines and then the banner.

use std::path::Path;

use reixa_ui_shared::{Update, UpdateBanner};
use reixa_ui_texts::update as words;
use reixa_update::{Build, DownloadError, Status};
use slint::ComponentHandle;

use crate::rules::{Notices, OldCopyRemoval, Phase, Problem, Shown, banner, cancel_applies};
use crate::state::{Core, Recorded};
use crate::updater::Updater;

impl Updater {
    /// Redraws the banner and Settings › Updates from the updater's state.
    pub(crate) fn redraw(&self) {
        let Some(window) = self.core.window.upgrade() else { return };
        let update = window.global::<Update>();
        show_settings(&update, &self.core);
        show_banner(&update, &self.core);
    }
}

/// The Settings lines, switches and controls.
fn show_settings(update: &Update<'_>, core: &Core) {
    let language = core.settings.language();
    let build = core.services.build;
    let state = core.state.borrow();
    let (automatic, skipped) =
        core.settings.read(|settings| (settings.check_automatically, settings.skipped_version.clone()));
    let target = match build {
        Build::Release(target) => Some(target.key()),
        Build::Source => None,
    };
    update.set_source_build(build == Build::Source);
    update.set_version_line(words::version_line(language, &core.services.current.to_string(), target).into());
    update.set_status_line(status_text(language, build, state.status.as_ref()).into());
    update.set_automatic(automatic);
    update.set_checking(state.check.is_some());
    update.set_skipped(skipped.unwrap_or_default().into());
    update.set_available(state.offer.is_some());
    update.set_downloading(state.phase != Phase::Idle);
    update.set_cancellable(cancel_applies(&state.phase));
}

/// The Settings status line: a source build's note, else what the last check found.
fn status_text(language: reixa_ui_texts::Language, build: Build, recorded: Option<&Recorded>) -> String {
    match (build, recorded) {
        (Build::Source, _) => words::status_line(language, Some(&Status::SourceBuild), ""),
        (Build::Release(_), None) => words::status_line(language, None, ""),
        (Build::Release(_), Some(recorded)) => words::status_line(language, Some(&recorded.status), &recorded.time),
    }
}

/// The banner: the most pressing state's sentence and its update-bar state.
fn show_banner(update: &Update<'_>, core: &Core) {
    let language = core.settings.language();
    let state = core.state.borrow();
    let offer = state
        .offer
        .as_ref()
        .map(|offer| offer.release.version.clone())
        .filter(|version| state.dismissed.as_ref() != Some(version));
    let old_copy = state.old_copy.as_ref().filter(|_| !state.old_copy_hidden).map(|old| old.location.as_path());
    let notices =
        Notices { problem: state.problem.as_ref(), offer: offer.as_ref(), old_copy, updated: state.updated.as_ref() };
    let shown = banner(&state.phase, notices);
    let (text, kind) = match shown {
        Shown::Hidden => (String::new(), UpdateBanner::Hidden),
        Shown::Downloading(version, progress) => {
            (words::downloading(language, &version.to_string(), progress), UpdateBanner::Downloading)
        }
        Shown::Installing(version) => (words::installing(language, &version.to_string()), UpdateBanner::Installing),
        Shown::Installed(version) => (words::installed(language, &version.to_string()), UpdateBanner::Installed),
        Shown::Problem => {
            let text = state.problem.as_ref().map(|problem| problem_text(language, problem, &core.services.program));
            (text.unwrap_or_default(), UpdateBanner::Problem)
        }
        Shown::Offer(version) => (words::offer(language, &version.to_string()), UpdateBanner::Offer),
        Shown::OldCopy(location) => (words::old_copy(language, &location.display().to_string()), UpdateBanner::OldCopy),
        Shown::Updated(version) => (words::updated(language, &version.to_string()), UpdateBanner::Updated),
    };
    update.set_banner_text(text.into());
    update.set_banner(kind);
}

/// A problem's sentence, in the language; the system's own words are never in it.
fn problem_text(language: reixa_ui_texts::Language, problem: &Problem, program: &Path) -> String {
    match problem {
        Problem::CheckFailed(reasons) => words::check_failed(language, reasons),
        Problem::Download { version, error: DownloadError::ChecksumMismatch, .. } => {
            words::checksum_refused(language, &version.to_string())
        }
        Problem::Download { version, error: DownloadError::Signature(_), .. } => {
            words::signature_refused(language, &version.to_string())
        }
        Problem::Download { version, page, error } => {
            words::download_failed(language, &version.to_string(), error, page)
        }
        Problem::Replace { page, error, .. } => {
            words::replace_failed(language, &program.display().to_string(), error, page)
        }
        Problem::SetupStopped { version, log, page } => {
            words::setup_stopped(language, &version.to_string(), &log.display().to_string(), page)
        }
        Problem::SetupNotStarted { version, page } => words::setup_not_started(language, &version.to_string(), page),
        Problem::RestartFailed => words::restart_failed(language),
        Problem::OldCopyNotRemoved(OldCopyRemoval::Declined) => {
            words::old_copy_not_removed(language, words::old_copy_declined(language))
        }
        Problem::OldCopyNotRemoved(OldCopyRemoval::Failed) => {
            words::old_copy_not_removed(language, words::old_copy_failed(language))
        }
    }
}
