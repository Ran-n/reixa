/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.633528
+ Revised: 	2026/12/24 23:19:10.818997
*/

//! The rig every test starts from: a headless window, settings in a scratch folder, a local forge
//! serving a signed release, a replacer that records what it was given, and a counter of the
//! window's closes.

use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use reixa_network::{HttpClient, HttpOptions, UreqHttp};
use reixa_test_forge::TestForge;
use reixa_ui_shared::{ReixaWindow, Update};
use reixa_ui_texts::Language;
use reixa_ui_update::{OldCopy, Settings, SharedSettings, UpdateServices, Updater, wire};
use reixa_update::signature::SecretKey;
use reixa_update::{Build, Form, InstallError, PendingSetup, Replacer, SourceUrls, Staged, Target};
use semver::Version;
use slint::ComponentHandle;

use elevated::fake_elevated;
pub use elevated::{ElevatedCalls, Uninstall};
pub use forge::Serve;
use forge::forge_serving;

mod elevated;
mod forge;

/// How long a test waits for a worker thread: generous, since a loaded machine is slow.
pub const WAIT: Duration = Duration::from_secs(30);
pub const PAGE: &str = "https://example.invalid/releases/1.1.0";

/// How the program's replacer behaves on a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    /// the new program starts itself
    Relaunch,
    /// the restart is refused
    Refused,
    /// an installer runs on the way out, and can't be started, as after a no to the administrator prompt
    SetupRefused,
}

/// What a test sets the rig up with.
pub struct Options {
    pub serve: Serve,
    pub build: Build,
    /// whether the updater may check on its own (the test driver turns it off)
    pub automatic: bool,
    pub settings: Settings,
    pub failed_setup: Option<PendingSetup>,
    pub restart: Restart,
    /// why the verified download can't be put in place, when it can't
    pub refusal: Option<InstallError>,
    /// the all-users copy the app found beside this one, when there is one
    pub old_copy: Option<OldCopy>,
    pub uninstall: Uninstall,
    pub elevated: ElevatedCalls,
}

impl Options {
    pub fn serving(serve: Serve) -> Self {
        Self {
            serve,
            build: Build::Release(Target::WindowsX86_64),
            automatic: false,
            settings: Settings::default(),
            failed_setup: None,
            restart: Restart::Relaunch,
            refusal: None,
            old_copy: None,
            uninstall: Uninstall::Removed,
            elevated: ElevatedCalls::default(),
        }
    }
}

/// Puts a verified file in place by copying it to `target`, and records what it did.
pub struct Recording {
    pub target: PathBuf,
    /// the BLAKE3 hash of every file put in place
    pub replaced: Mutex<Vec<String>>,
    /// the arguments of every restart
    pub restarts: Mutex<Vec<Vec<String>>>,
    /// the arguments of every time the old copy was opened again
    pub reopened: Mutex<Vec<Vec<String>>>,
    restart: Restart,
    refusal: Option<InstallError>,
}

impl Replacer for Recording {
    fn replace(&self, file: &dyn Staged) -> Result<(), InstallError> {
        if let Some(refusal) = &self.refusal {
            return Err(refusal.clone());
        }
        std::fs::copy(file.path(), &self.target).map_err(|error| InstallError::Replace(error.to_string()))?;
        self.replaced.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(file.blake3().to_owned());
        Ok(())
    }

    fn restart(&self, _program: &Path, arguments: &[String]) -> io::Result<()> {
        self.restarts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(arguments.to_vec());
        match self.restart {
            Restart::Refused | Restart::SetupRefused => Err(io::Error::other("refused by the test")),
            Restart::Relaunch => Ok(()),
        }
    }

    fn installs_on_restart(&self) -> bool {
        self.restart == Restart::SetupRefused
    }

    fn reopen(&self, _program: &Path, arguments: &[String]) -> io::Result<()> {
        self.reopened.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(arguments.to_vec());
        Ok(())
    }
}

/// One test's window, settings, forge and updater.
pub struct Rig {
    pub forge: TestForge,
    pub window: ReixaWindow,
    pub settings: SharedSettings,
    pub updater: Updater,
    pub replacer: Arc<Recording>,
    pub closes: Rc<Cell<u32>>,
    /// the scratch folder, kept until the rig is dropped
    _scratch: tempfile::TempDir,
}

/// What the services share with the rig: the replacer, the close counter and the scratch folder.
struct Ports {
    replacer: Arc<Recording>,
    closes: Rc<Cell<u32>>,
    dir: PathBuf,
}

impl Rig {
    /// The Settings line as the window shows it.
    pub fn window_status(&self) -> String {
        self.window.global::<Update>().get_status_line().to_string()
    }

    pub fn serving(serve: Serve) -> Rig {
        Rig::with(Options::serving(serve))
    }

    /// The rig, started: its settings are read and its schedule planned.
    pub fn with(options: Options) -> Rig {
        i_slint_backend_testing::init_no_event_loop();
        let dir = tempfile::tempdir().expect("a scratch folder");
        let key = SecretKey::generate().expect("a release key");
        let forge = forge_serving(options.serve, &key);
        let replacer = Arc::new(Recording {
            target: dir.path().join("reixa.exe"),
            replaced: Mutex::default(),
            restarts: Mutex::default(),
            reopened: Mutex::default(),
            restart: options.restart,
            refusal: options.refusal.clone(),
        });
        let closes = Rc::new(Cell::new(0));
        let ports = Ports { replacer: replacer.clone(), closes: closes.clone(), dir: dir.path().to_owned() };
        let services = services(&forge, &key, &options, ports);
        let settings = SharedSettings::new(dir.path().join("update.json"), options.settings, Language::English);
        let window = ReixaWindow::new().expect("a headless window");
        let updater = wire(&window, &settings, services);
        updater.start();
        Rig { forge, window, settings, updater, replacer, closes, _scratch: dir }
    }
}

fn services(forge: &TestForge, key: &SecretKey, options: &Options, ports: Ports) -> UpdateServices {
    let urls = SourceUrls { github: forge.url("/github"), gitlab: forge.url("/gitlab"), overridden: true };
    let closes = ports.closes;
    UpdateServices {
        http_for: Arc::new(|_purpose| {
            let options = HttpOptions {
                user_agent: "reixa-test".to_owned(),
                connect_timeout: Duration::from_secs(5),
                total_timeout: Some(Duration::from_secs(30)),
                https_only: false,
            };
            let http: Arc<dyn HttpClient> = Arc::new(UreqHttp::new(&options));
            Ok(http)
        }),
        sources: urls,
        keys: vec![key.public()],
        build: options.build,
        form: Form::Portable,
        current: Version::new(1, 0, 0),
        download_folder: ports.dir.join("updates"),
        replacer: ports.replacer,
        program: ports.dir.join("reixa.exe"),
        automatic_checks: options.automatic,
        newer_data: Arc::new(AtomicBool::new(false)),
        failed_setup: options.failed_setup.clone(),
        clock: Arc::new(|| Timestamp::from_second(1_800_000_000).expect("a timestamp")),
        local: jiff::tz::TimeZone::UTC,
        request_close: Rc::new(move || closes.set(closes.get() + 1)),
        old_copy: options.old_copy.clone(),
        run_elevated: fake_elevated(options.uninstall, options.elevated.clone()),
    }
}
