/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.279300
+ Revised: 	2026/12/23 21:47:57.012089
*/

//! Asking every source at once and deciding what, if anything, to offer.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use reixa_network::HttpError;
use semver::Version;

use crate::release::{Asset, Release, ReleaseError};
use crate::source::ReleaseSource;
use crate::target::{Build, Form};

mod tally;

use tally::Tally;

/// A source that hasn't answered by then counts as failed (its own HTTP timeouts end it sooner).
pub const CHECK_DEADLINE: Duration = Duration::from_secs(90);

/// What a check looks for: this build's files, in the form this copy installs from: the setup
/// for a copy the installer put in place (so its shortcuts and uninstaller are renewed too), the
/// portable program otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Want {
    pub build: Build,
    pub form: Form,
}

impl Want {
    pub fn portable(build: Build) -> Self {
        Self { build, form: Form::Portable }
    }
}

/// A release with this target's program, checksum and signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub release: Release,
    pub binary: Asset,
    pub checksum: Asset,
    pub signature: Asset,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    SourceBuild,
    UpToDate,
    Available(Box<Offer>),
    /// Newer, but this target's program, `.b3` or `.minisig` is missing.
    NoBuild(Version),
    Skipped(Version),
    /// Every source failed: `(source, reason)` in source order.
    Failed(Vec<(String, ReleaseError)>),
}

/// Offered when newer and either a full release or the running one is a pre-release too.
pub fn is_offered(candidate: &Version, current: &Version) -> bool {
    candidate > current && (candidate.pre.is_empty() || !current.pre.is_empty())
}

/// Asks every source at the same time; a slow one costs only its own wait.
pub fn check(want: Want, current: &Version, skipped: Option<&Version>, sources: &[Arc<dyn ReleaseSource>]) -> Status {
    if want.build == Build::Source {
        return Status::SourceBuild;
    }
    let answers = gather(sources, CHECK_DEADLINE);
    let named = sources.iter().map(|source| source.name().to_owned()).zip(answers).collect();
    decide(want, current, skipped, named)
}

/// The running version's own release, in the form `want` asks for: what an installed copy that an
/// older updater swapped needs to finish its update. `None` when it isn't there or no source answered.
pub fn own_release(want: Want, current: &Version, sources: &[Arc<dyn ReleaseSource>]) -> Option<Offer> {
    let Build::Release(target) = want.build else { return None };
    gather(sources, CHECK_DEADLINE)
        .into_iter()
        .filter_map(|answer| {
            answer.inspect_err(|error| tracing::debug!(target: "reixa::update", %error, "a source failed")).ok()
        })
        .filter(|release| release.version == *current)
        .find_map(|release| tally::offer_for(release, target, want.form))
}

/// Each source's answer, in source order, waiting at most `deadline` for all of them. A source
/// still silent then times out; one that panics answers `Crashed` at once; one whose thread can't
/// start is `Crashed` too.
fn gather(sources: &[Arc<dyn ReleaseSource>], deadline: Duration) -> Vec<Result<Release, ReleaseError>> {
    let (sender, receiver) = mpsc::channel();
    let mut answers: Vec<Option<Result<Release, ReleaseError>>> = sources.iter().map(|_| None).collect();
    for (index, source) in sources.iter().enumerate() {
        let (sender, source) = (sender.clone(), source.clone());
        let spawned = std::thread::Builder::new().name("reixa-update-source".to_owned()).spawn(move || {
            // A panic inside the source is caught here, so it answers `Crashed` instead of timing out.
            let answer = catch_unwind(AssertUnwindSafe(|| source.latest())).unwrap_or_else(|_| {
                tracing::error!(target: "reixa::update", "a source's check panicked");
                Err(ReleaseError::Crashed)
            });
            // The receiver is gone only after the deadline; the late answer is then unwanted.
            if sender.send((index, answer)).is_err() {
                tracing::debug!(target: "reixa::update", "a source answered after the check stopped waiting");
            }
        });
        if let Err(error) = spawned {
            tracing::warn!(target: "reixa::update", %error, "could not start a source's thread");
            answers[index] = Some(Err(ReleaseError::Crashed));
        }
    }
    drop(sender);
    let timed_out = wait_for(&receiver, &mut answers, deadline);
    let silent = if timed_out { ReleaseError::Http(HttpError::Timeout) } else { ReleaseError::Crashed };
    answers.into_iter().map(|answer| answer.unwrap_or_else(|| Err(silent.clone()))).collect()
}

/// Receives answers into `answers` until all have come or the deadline passes. Returns whether
/// the deadline is what ended the wait (a silent source then timed out, not crashed).
fn wait_for(
    receiver: &mpsc::Receiver<(usize, Result<Release, ReleaseError>)>,
    answers: &mut [Option<Result<Release, ReleaseError>>],
    deadline: Duration,
) -> bool {
    let end = Instant::now() + deadline;
    let mut pending = answers.iter().filter(|answer| answer.is_none()).count();
    while pending > 0 {
        let Some(left) = end.checked_duration_since(Instant::now()) else { return true };
        match receiver.recv_timeout(left) {
            Ok((index, answer)) => {
                answers[index] = Some(answer);
                pending -= 1;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => return true,
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
    false
}

/// The decision over the sources' answers, in source order.
pub fn decide(
    want: Want,
    current: &Version,
    skipped: Option<&Version>,
    answers: Vec<(String, Result<Release, ReleaseError>)>,
) -> Status {
    let Build::Release(target) = want.build else { return Status::SourceBuild };
    let mut tally = Tally::new(target, want.form, current);
    for (name, answer) in answers {
        tally.add(name, answer);
    }
    if !tally.answered {
        return Status::Failed(tally.reasons);
    }
    let is_skipped = |version: &Version| skipped.is_some_and(|skipped| version <= skipped);
    if let Some(offer) = tally.complete {
        let version = &offer.release.version;
        return if is_skipped(version) { Status::Skipped(version.clone()) } else { Status::Available(Box::new(offer)) };
    }
    match tally.newest_offered {
        Some(version) if is_skipped(&version) => Status::Skipped(version),
        Some(version) => Status::NoBuild(version),
        None => Status::UpToDate,
    }
}

#[cfg(test)]
mod tests;
