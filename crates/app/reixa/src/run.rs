/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:47:54.904793
+ Revised: 	2026/12/27 01:44:13.952803
*/

//! One run of the app: the start, the tray and the window, and the clean end. Reixa lives in the tray; its
//! window opens only when asked for.

use std::cell::RefCell;
use std::error::Error;
use std::io::Write as _;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clavren_client::{Background, Client};
use reixa_layout::{Document, Layout, Settings};
use reixa_storage::Loaded;
use reixa_ui_shared::{ReixaTray, ReixaWindow};
use reixa_ui_texts::Language;
use reixa_ui_update::rules::Lock;
use reixa_ui_update::{SharedSettings, Updater};
use reixa_windows::autostart;
use reixa_windows::instance::{self, Instance, Request, Show};
use slint::ComponentHandle as _;

use crate::actions::{self, Desk};
use crate::history::Undo;
use crate::keeper::{Holding, Keeper, Snapshot};
use crate::places::{Copy, Places};
use crate::view::{self, Chosen};
use crate::{about, language, licence, updating};

const HIDDEN: &str = "--minimized";
/// An updated copy, started by the one it replaces, which is still ending.
const RESTARTED: &str = "--restarted";
const OLD_COPY_ENDS_WITHIN: Duration = Duration::from_secs(45);

thread_local! {
    /// What the keeper's news is drawn on; it lives on the interface's thread.
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

struct Screen {
    window: ReixaWindow,
    tray: ReixaTray,
    desk: Rc<Desk>,
    updater: Updater,
    updates: SharedSettings,
    client: Arc<Client>,
    /// What the last question about the licence got.
    answer: RefCell<licence::Answer>,
    /// The daily check.
    checks: Option<Background>,
    /// The name of the logon entry; a trial copy has none.
    entry: Option<&'static str>,
    /// The settings last put in force.
    applied: RefCell<Option<Settings>>,
}

/// `--version`, written to the terminal it was asked from.
#[must_use]
pub fn print_version() -> ExitCode {
    reixa_desktop::attach_parent_console();
    let mut out = std::io::stdout();
    let written = writeln!(out, "Reixa {}", env!("CARGO_PKG_VERSION")).and_then(|()| out.flush());
    if written.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// `--quit`, which the installer uses before it replaces a running copy: that one saves and ends.
#[must_use]
pub fn ask_to_quit() -> ExitCode {
    if instance::ask_to_quit(Places::find().entry()) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The whole app, until it is asked to quit.
#[must_use]
pub fn run(arguments: &[String]) -> ExitCode {
    let places = Places::find();
    let Some(instance) = claim(&places, arguments) else { return ExitCode::SUCCESS };
    let logger = reixa_logging::install();
    if let Err(error) = logger.open(&places.data) {
        log::error!("the log can't be written to {}: {error}", places.data.display());
    }
    log_panics();
    log::info!("starting Reixa {}", env!("CARGO_PKG_VERSION"));
    let ended = live(&places, instance, arguments);
    if let Err(error) = &ended {
        log::error!("Reixa could not start: {error}");
        reixa_desktop::show_error_box("Reixa", reixa_ui_texts::not_started(language::of("")));
    }
    logger.close();
    if ended.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// This copy's mark, or `None` when another copy runs. After an update, the copy that ends is waited for.
fn claim(places: &Places, arguments: &[String]) -> Option<Instance> {
    let has = |flag: &str| arguments.iter().any(|a| a == flag);
    if !has(RESTARTED) {
        return Instance::claim(places.entry(), if has(HIDDEN) { Show::Nothing } else { Show::Window });
    }
    let until = Instant::now() + OLD_COPY_ENDS_WITHIN;
    loop {
        let claimed = Instance::claim(places.entry(), Show::Nothing);
        if claimed.is_some() || Instant::now() >= until {
            return claimed;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn live(places: &Places, instance: Instance, arguments: &[String]) -> Result<(), Box<dyn Error>> {
    // for the installer, which sees that this copy runs; held until the process ends
    let _mark = reixa_desktop::RunningMark::hold();
    reixa_windows::use_real_pixels();
    places.bring_old_layouts();
    let (document, first_time) = load(places)?;
    let mut screen = build(places, document)?;
    screen.obey_licence();
    let licensed = screen.client.status().is_licensed();
    if first_time || !licensed || !arguments.iter().any(|a| a == HIDDEN) {
        screen.window.show()?;
    }
    screen.updater.start();
    screen.checks = Some(Background::spawn(Arc::clone(&screen.client), |outcome| answered(Ok(outcome)))?);
    SCREEN.set(Some(screen));
    answer_second_starts(instance)?;
    slint::run_event_loop_until_quit()?;
    end();
    Ok(())
}

fn build(places: &Places, document: Document) -> Result<Screen, Box<dyn Error>> {
    let spoken = language::of(&document.settings.language);
    let window = ReixaWindow::new()?;
    // Slint knows its translations only once a window exists
    select(spoken);
    let tray = ReixaTray::new()?;
    let keeper = Keeper::start(document, places.layouts(), |s| {
        // Fails only when the interface has ended, and then there is nothing to draw on.
        let _ = slint::invoke_from_event_loop(move || draw(s));
    })?;
    let desk = Rc::new(Desk { keeper, now: RefCell::default(), chosen: RefCell::new(Chosen::default()) });
    actions::connect(&window, &desk);
    about::fill(&window);
    connect_tray(&tray, &window, &desk);
    let t = tray.as_weak();
    window.on_news(move |news| t.upgrade().iter().for_each(|tray| tray.set_news(news.clone())));
    let updates = SharedSettings::load(places.updater(), spoken);
    let services = updating::services(&places.cache, places.copy);
    if places.copy == Copy::Real {
        updating::start_up_chores(&services);
    }
    let updater = reixa_ui_update::wire(&window, &updates, services);
    let client = licence::client();
    licence::connect(&window, &client, answered);
    let answer = RefCell::new(Ok(client.status()));
    Ok(Screen {
        window,
        tray,
        desk,
        updater,
        updates,
        client,
        answer,
        checks: None,
        entry: (places.copy == Copy::Real).then(|| places.entry()),
        applied: RefCell::default(),
    })
}

/// Every way of quitting ends here: a download stops, the keeper saves, and an installed update starts.
fn end() {
    let Some(screen) = SCREEN.take() else { return };
    let mut arguments = vec![RESTARTED.to_owned()];
    if !screen.window.window().is_visible() {
        arguments.push(HIDDEN.to_owned());
    }
    let plan = screen.updater.quit();
    let Screen { checks, desk, window, tray, .. } = screen;
    // the layouts are saved and the icon goes first: a licence check under way can take half a minute to end
    drop((desk, window, tray));
    if let Some(checks) = checks {
        checks.stop();
    }
    let restart = plan.finish(&arguments);
    log::info!("ended ({restart:?})");
}

/// Takes an answer about the licence from any thread to the window.
fn answered(answer: licence::Answer) {
    let _ = slint::invoke_from_event_loop(move || {
        SCREEN.with_borrow(|screen| {
            let Some(screen) = screen else { return };
            let before = licence_holds(&screen.window);
            *screen.answer.borrow_mut() = answer;
            screen.obey_licence();
            if before && !licence_holds(&screen.window) {
                bring_up(&screen.window.as_weak());
            }
        });
    });
}

fn licence_holds(window: &ReixaWindow) -> bool {
    window.global::<reixa_ui_shared::Licence>().get_licensed()
}

/// Puts every panic in the log, with its place: a release build has no console.
fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        before(info);
    }));
}

fn connect_tray(tray: &ReixaTray, window: &ReixaWindow, desk: &Rc<Desk>) {
    let w = window.as_weak();
    tray.on_open_window(move || bring_up(&w));
    let w = window.as_weak();
    tray.on_open_about(move || {
        if let Some(window) = w.upgrade() {
            window.set_in_settings(true);
        }
        bring_up(&w);
    });
    let d = Rc::clone(desk);
    tray.on_toggle_pause(move || d.keeper.toggle_pause());
    let d = Rc::clone(desk);
    tray.on_open_layout(move |i| d.keeper.change(Undo::Not, move |doc, _| doc.active = i as usize));
    tray.on_quit(|| drop(slint::quit_event_loop()));
}

fn bring_up(window: &slint::Weak<ReixaWindow>) {
    let Some(window) = window.upgrade() else { return };
    about::follow_windows(&window);
    let _ = window.show();
    window.window().set_minimized(false);
    reixa_windows::windows::focus_own();
}

fn draw(s: Snapshot) {
    SCREEN.with_borrow(|screen| {
        let Some(screen) = screen else { return };
        // the language first: what is drawn is worded in it
        screen.apply(&s.document.settings);
        view::draw(&screen.window, &s, *screen.desk.chosen.borrow());
        screen.tray.set_layouts(view::list(s.document.layouts.iter().map(|l| l.name.as_str().into())));
        screen.tray.set_active(s.document.active as i32);
        screen.tray.set_paused(s.paused);
        *screen.desk.now.borrow_mut() = s;
    });
}

impl Screen {
    /// Puts changed settings in force outside the window.
    fn apply(&self, new: &Settings) {
        let old = self.applied.replace(Some(new.clone()));
        if old.as_ref().is_none_or(|o| o.language != new.language) {
            self.speak(&new.language);
        }
        if old.as_ref().is_none_or(|o| o.start_with_windows != new.start_with_windows) {
            self.start_with_windows(new.start_with_windows);
        }
    }

    /// Holds windows only while the licence is valid, and shows where it stands.
    fn obey_licence(&self) {
        let status = self.client.status();
        self.desk.keeper.allow(if status.is_licensed() { Holding::Allowed } else { Holding::Locked });
        self.updater.set_locked(if status.is_licensed() { Lock::Open } else { Lock::Locked });
        licence::draw(&self.window, &status, &self.answer.borrow(), self.updates.language());
    }

    /// Changes the language of the screens and of what Rust words.
    fn speak(&self, code: &str) {
        let language = language::of(code);
        select(language);
        self.updates.set_language(language);
        self.updater.reword();
        self.obey_licence();
    }

    /// Brings the logon entry in line with the setting, also when the program was moved.
    #[expect(clippy::fn_params_excessive_bools, reason = "the setting itself")]
    fn start_with_windows(&self, on: bool) {
        let Some(entry) = self.entry else { return };
        let command = std::env::current_exe().ok().map(|exe| format!("\"{}\" {HIDDEN}", exe.display()));
        let wanted = command.filter(|_| on);
        if autostart::command(entry) == wanted {
            return;
        }
        if let Err(error) = autostart::set(entry, wanted.as_deref()) {
            log::error!("starting with Windows couldn't be changed: {error}");
        }
    }
}

fn answer_second_starts(instance: Instance) -> std::io::Result<()> {
    std::thread::Builder::new().name("reixa-instance".into()).spawn(move || {
        while let Some(request) = instance.wait_for_request() {
            let _ = slint::invoke_from_event_loop(move || match request {
                Request::Show => SCREEN.with_borrow(|s| s.iter().for_each(|s| bring_up(&s.window.as_weak()))),
                Request::Quit => drop(slint::quit_event_loop()),
            });
        }
    })?;
    Ok(())
}

/// The saved document, and whether this is the first start.
fn load(places: &Places) -> std::io::Result<(Document, bool)> {
    match reixa_storage::load(&places.layouts())? {
        Loaded::Found(document) => Ok((document, false)),
        missing => {
            if let Loaded::Damaged(aside) = missing {
                log::error!("the layouts were damaged; kept as {}", aside.display());
            }
            let first = Layout { name: "1".into(), ..Layout::default() };
            Ok((Document { layouts: vec![first], ..Document::default() }, true))
        }
    }
}

fn select(language: Language) {
    if let Err(error) = slint::select_bundled_translation(language.folder()) {
        log::error!("no texts in {language:?}: {error}");
    }
}
