/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:21.646872
+ Revised: 	2026/12/23 18:39:20.892128
*/

//! Reixa keeps windows in grids. It lives in the tray; its window opens only when asked for.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

use reixa_layout::{Document, Layout, Settings};
use reixa_storage::Loaded;
use reixa_ui_shared::{ReixaTray, ReixaWindow};
use reixa_windows::autostart;
use reixa_windows::instance::{Instance, Show};
use slint::ComponentHandle as _;

use reixa::about;
use reixa::actions::{self, Desk};
use reixa::keeper::{Keeper, Snapshot, Undo};
use reixa::view::{self, Chosen};

const HIDDEN: &str = "--minimized";

thread_local! {
    /// What the keeper's news is drawn on; it lives on the interface's thread.
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

struct Screen {
    window: ReixaWindow,
    tray: ReixaTray,
    desk: Rc<Desk>,
    /// The settings last put in force.
    applied: RefCell<Option<Settings>>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let hidden = std::env::args().any(|a| a == HIDDEN);
    let show = if hidden { Show::Nothing } else { Show::Window };
    let Some(instance) = Instance::claim(&entry_name(), show) else { return Ok(()) };
    reixa_windows::use_real_pixels();
    let (document, first_time) = load()?;
    select_language(&document.settings.language);
    let window = ReixaWindow::new()?;
    let tray = ReixaTray::new()?;
    let keeper = Keeper::start(document, file(), |s| {
        // Fails only when the interface has ended, and then there is nothing to draw on.
        let _ = slint::invoke_from_event_loop(move || draw(s));
    })?;
    let desk = Rc::new(Desk { keeper, now: RefCell::default(), chosen: RefCell::new(Chosen::default()) });
    actions::connect(&window, &desk);
    about::fill(&window);
    connect_tray(&tray, &window, &desk);
    if !hidden || first_time {
        window.show()?;
    }
    SCREEN.set(Some(Screen { window, tray, desk, applied: RefCell::default() }));
    answer_second_starts(instance)?;
    slint::run_event_loop_until_quit()?;
    // Stops the keeper, which saves what is left.
    SCREEN.take();
    Ok(())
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
        view::draw(&screen.window, &s, *screen.desk.chosen.borrow());
        screen.tray.set_layouts(view::list(s.document.layouts.iter().map(|l| l.name.as_str().into())));
        screen.tray.set_active(s.document.active as i32);
        screen.tray.set_paused(s.paused);
        screen.apply(&s.document.settings);
        *screen.desk.now.borrow_mut() = s;
    });
}

impl Screen {
    /// Puts changed settings in force outside the window.
    fn apply(&self, new: &Settings) {
        let old = self.applied.replace(Some(new.clone()));
        if old.as_ref().is_none_or(|o| o.language != new.language) {
            select_language(&new.language);
        }
        if old.as_ref().is_none_or(|o| o.start_with_windows != new.start_with_windows) {
            start_with_windows(new.start_with_windows);
        }
    }
}

/// Brings the logon entry in line with the setting, also when the program was moved.
#[expect(clippy::fn_params_excessive_bools, reason = "the setting itself")]
fn start_with_windows(on: bool) {
    let command = std::env::current_exe().ok().map(|exe| format!("\"{}\" {HIDDEN}", exe.display()));
    let wanted = command.filter(|_| on);
    if autostart::command(&entry_name()) == wanted {
        return;
    }
    if let Err(e) = autostart::set(&entry_name(), wanted.as_deref()) {
        eprintln!("could not change starting with windows: {e}");
    }
}

fn answer_second_starts(instance: Instance) -> std::io::Result<()> {
    std::thread::Builder::new().name("reixa-instance".into()).spawn(move || {
        while instance.wait_for_request() {
            let show = || SCREEN.with_borrow(|s| s.iter().for_each(|s| bring_up(&s.window.as_weak())));
            let _ = slint::invoke_from_event_loop(show);
        }
    })?;
    Ok(())
}

/// The saved document, and whether this is the first start.
fn load() -> std::io::Result<(Document, bool)> {
    match reixa_storage::load(&file())? {
        Loaded::Found(document) => Ok((document, false)),
        Loaded::Missing | Loaded::Damaged(_) => {
            let first = Layout { name: "1".into(), ..Layout::default() };
            Ok((Document { layouts: vec![first], ..Document::default() }, true))
        }
    }
}

/// `REIXA_DATA` names another folder, for tests and for trying a build beside the real one.
fn data() -> (PathBuf, bool) {
    match std::env::var_os("REIXA_DATA") {
        Some(folder) => (folder.into(), true),
        None => (PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("reixa"), false),
    }
}

fn file() -> PathBuf {
    data().0.join("reixa.json")
}

/// The name of the logon entry and of the running copy's mark.
fn entry_name() -> String {
    if data().1 { "ReixaTrial".into() } else { "Reixa".into() }
}

fn select_language(chosen: &str) {
    let system = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    let language = if chosen.is_empty() { system.split(['-', '_']).next().unwrap_or_default() } else { chosen };
    let language = if language == "gl" { "gl" } else { "" };
    if let Err(e) = slint::select_bundled_translation(language) {
        eprintln!("no texts in {language}: {e}");
    }
}
