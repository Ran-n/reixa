/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.501439
+ Revised: 	2026/12/24 18:42:01.407358
*/

//! The updater's concrete pieces for Reixa: HTTPS, the program swap (`replacer`) or, for an
//! installed copy, its installer (`setup`), the administrator's run (`helper`), the Windows
//! installed-app record (`record`), and the start-up chores. `main` calls [`replace_installed`] for
//! the administrator's run before any window, and [`start_up_chores`] once the window exists.

mod helper;
mod old_copy;
mod record;
mod replacer;
mod setup;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, SystemTime};

use reixa_desktop::remove_leftovers;
use reixa_network::{HttpClient, HttpOptions, UreqHttp};
use reixa_ui_update::{HttpFactory, Purpose, UpdateServices};
use reixa_update::signature::trusted_keys;
use reixa_update::{
    Form, InstallRecord, Replacer, SourceUrls, build, clean_leftovers, current_version, download_folder,
    is_installed_copy, sync_registration,
};
use semver::Version;

use crate::places::Copy;
use record::WindowsRecord;
use replacer::{MoveOnto, SelfReplace};
use setup::RunSetup;

pub use helper::replace_installed;

const LOG: &str = "reixa::update";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// A backstop only: the download enforces its own 30-minute and stall limits.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(31 * 60);

/// The updater's services for this run. `cache` holds the download folder; a trial copy never checks by itself.
#[must_use]
pub fn services(cache: &Path, copy: Copy) -> UpdateServices {
    let scratch = reixa_update::overrides::value(reixa_update::overrides::REPLACE_VAR).map(PathBuf::from);
    let program = scratch.clone().unwrap_or_else(program_path);
    let downloads = download_folder(cache);
    let installed = scratch.is_none().then(|| installed_folder(&program)).flatten();
    let form = if installed.is_some() { Form::Setup } else { Form::Portable };
    let replacer = replacer(scratch, installed, &program, &downloads);
    let sources = SourceUrls::current();
    let current = current_version();
    let old_copy = old_copy::find(&program);
    UpdateServices {
        http_for: http_factory(if sources.overridden { Transport::PlainAllowed } else { Transport::Secure }),
        sources,
        keys: trusted_keys(),
        build: build(),
        form,
        failed_setup: setup::failed_setup(&downloads, &current),
        current,
        download_folder: downloads,
        replacer,
        program,
        automatic_checks: copy == Copy::Real,
        newer_data: Arc::new(AtomicBool::new(false)),
        clock: Arc::new(jiff::Timestamp::now),
        local: jiff::tz::TimeZone::system(),
        request_close: Rc::new(request_close),
        old_copy,
        run_elevated: Arc::new(reixa_desktop::run_elevated),
    }
}

/// Clears old downloads and what an earlier copy left beside the program, and brings the installed-app
/// record to this version when it is behind. On its own thread (`reixa-update-chores`).
pub fn start_up_chores(services: &UpdateServices) {
    let (downloads, program, version) =
        (services.download_folder.clone(), services.program.clone(), services.current.clone());
    let spawned = thread::Builder::new().name("reixa-update-chores".to_owned()).spawn(move || {
        let deleted = clean_leftovers(&downloads, SystemTime::now());
        if deleted > 0 {
            log::info!(target: LOG, "{deleted} old update downloads deleted");
        }
        remove_leftovers(&program);
        bring_record_up_to_date(&program, &version);
    });
    if let Err(error) = spawned {
        log::warn!(target: LOG, "the start-up update chores couldn't run: {error}");
    }
}

/// The installed-app record names this folder and an older version: write this one.
fn bring_record_up_to_date(program: &Path, version: &Version) {
    let Some(folder) = program.parent() else { return };
    match sync_registration(&WindowsRecord::per_user(), folder, &|| Ok(version.clone())) {
        Ok(outcome) => log::debug!(target: LOG, "installed-app record: {outcome:?}"),
        Err(error) => log::warn!(target: LOG, "installed-app record not updated: {error}"),
    }
    // Usually the administrator's run wrote this one. A Reixa that was itself running as administrator replaced
    // the program without that run, and can write it now; without those rights it is left as it is.
    match sync_registration(&WindowsRecord::all_users(), folder, &|| Ok(version.clone())) {
        Ok(outcome) => log::debug!(target: LOG, "installed-app record for all users: {outcome:?}"),
        Err(error) => log::debug!(target: LOG, "installed-app record for all users not updated: {error}"),
    }
}

fn program_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|error| {
        log::warn!(target: LOG, "the program's own path is unknown; updates are refused: {error}");
        PathBuf::new()
    })
}

/// The program's folder when it is the copy the installer put in place, for this user or for all.
fn installed_folder(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?;
    let (own, shared) = (WindowsRecord::per_user(), WindowsRecord::all_users());
    is_recorded(folder, &[&own, &shared]).then(|| folder.to_owned())
}

/// Whether one of the records names this folder. One that can't be read counts as not naming it.
fn is_recorded(folder: &Path, records: &[&dyn InstallRecord]) -> bool {
    records.iter().any(|record| {
        is_installed_copy(*record, folder).unwrap_or_else(|error| {
            log::warn!(target: LOG, "an installed-app record couldn't be read: {error}");
            false
        })
    })
}

/// What puts a verified download in place: the scratch file in tests, the installer for an
/// installed copy, else the program's own swap.
fn replacer(
    scratch: Option<PathBuf>,
    installed: Option<PathBuf>,
    program: &Path,
    downloads: &Path,
) -> Arc<dyn Replacer> {
    match (scratch, installed) {
        (Some(target), _) => Arc::new(MoveOnto { target }),
        (None, Some(folder)) => Arc::new(RunSetup::new(folder, downloads.to_owned())),
        (None, None) => Arc::new(SelfReplace { program: program.to_owned() }),
    }
}

/// Whether the release sources may be reached over plain HTTP: only a debug override's local server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transport {
    Secure,
    PlainAllowed,
}

/// A client per purpose, each with its own time limit. Only a debug override's local server may be
/// reached over plain HTTP.
fn http_factory(transport: Transport) -> HttpFactory {
    Arc::new(move |purpose: Purpose| {
        let options = HttpOptions {
            user_agent: format!("Reixa/{}", current_version()),
            connect_timeout: CONNECT_TIMEOUT,
            total_timeout: Some(match purpose {
                Purpose::Check => CHECK_TIMEOUT,
                Purpose::Download => DOWNLOAD_TIMEOUT,
            }),
            https_only: transport == Transport::Secure,
        };
        let http: Arc<dyn HttpClient> = Arc::new(UreqHttp::new(&options));
        Ok(http)
    })
}

/// Closes the window the way its close button does; the app's quit path then runs.
fn request_close() {
    if let Err(error) = slint::quit_event_loop() {
        log::warn!(target: LOG, "the window couldn't be closed for the restart: {error}");
    }
}

#[cfg(test)]
mod tests {
    use reixa_update::RecordValues;

    use super::*;

    struct Record(Result<Option<&'static str>, String>);

    impl InstallRecord for Record {
        fn installed_folder(&self) -> Result<Option<PathBuf>, String> {
            self.0.clone().map(|folder| folder.map(PathBuf::from))
        }

        fn version(&self) -> Result<Option<String>, String> {
            Ok(None)
        }

        fn write(&self, _: &RecordValues) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn a_copy_for_one_user_or_for_all_updates_through_the_installer() {
        let shared = Path::new(r"C:\Program Files\Reixa");
        let (none, all) = (Record(Ok(None)), Record(Ok(Some(r"C:\Program Files\Reixa\"))));
        assert!(is_recorded(shared, &[&none, &all]), "for all users");
        assert!(is_recorded(shared, &[&all, &none]), "for one");
        assert!(is_recorded(shared, &[&Record(Err("denied".into())), &all]), "the other record still counts");
        assert!(!is_recorded(Path::new(r"D:\tools"), &[&none, &all]), "a portable copy");
    }
}
