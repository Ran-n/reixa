/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/25 16:57:40.937882
+ Revised: 	2026/12/27 01:44:14.006471
*/

//! What is being typed is saved before a click elsewhere does its work, and everything can be reached with the keyboard.

use std::cell::RefCell;
use std::rc::Rc;

use reixa_ui_shared::ReixaWindow;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, WindowEvent};
use slint::{PhysicalSize, SharedString};

use super::{Picture, SIZE, click, picture, settle};

type Told = Rc<RefCell<Vec<String>>>;

pub fn press(paper: &MinimalSoftwareWindow, text: impl Into<SharedString>) {
    let text = text.into();
    paper.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    paper.dispatch_event(WindowEvent::KeyReleased { text });
    slint::platform::update_timers_and_animations();
}

/// Notes in order what the window asks for.
fn listen(window: &ReixaWindow) -> Told {
    let told = Told::default();
    let t = Rc::clone(&told);
    window.on_rename_layout(move |name| t.borrow_mut().push(format!("name {name}")));
    let t = Rc::clone(&told);
    window.on_open_layout(move |i| t.borrow_mut().push(format!("open {i}")));
    let t = Rc::clone(&told);
    window.on_add_layout(move || t.borrow_mut().push("add".into()));
    let t = Rc::clone(&told);
    window.on_remove_layout(move || t.borrow_mut().push("remove".into()));
    let t = Rc::clone(&told);
    window.on_rename_grid(move |name| t.borrow_mut().push(format!("grid {name}")));
    let t = Rc::clone(&told);
    window.on_add_grid(move |monitor| t.borrow_mut().push(format!("on {monitor}")));
    let t = Rc::clone(&told);
    window.on_set_rule(move |i, r| t.borrow_mut().push(format!("rule {i} {} {}", r.app, r.running)));
    let t = Rc::clone(&told);
    window.on_choose(move |grid, row, col, more| t.borrow_mut().push(format!("cell {grid} {row} {col} {more}")));
    told
}

/// With the options of the first grid open.
pub fn type_and_tab(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Vec<Picture> {
    names_are_saved_first(paper, window);
    a_rule_is_saved_whole(paper, window);
    let mut seen = vec![the_keyboard_reaches_everything(paper, window)];
    seen.extend(small_and_unsaved(paper, window));
    seen
}

/// The name goes to the layout or grid it was typed for, not to the one the click opens, adds or leaves.
fn names_are_saved_first(paper: &MinimalSoftwareWindow, window: &ReixaWindow) {
    let told = listen(window);
    for (name, elsewhere, then) in [
        ((420.0, 25.0), (100.0, 96.0), "open 1"),
        ((420.0, 25.0), (100.0, 134.0), "add"),
        ((420.0, 25.0), (473.0, 25.0), "remove"),
        ((1090.0, 33.0), (506.0, 360.0), "on B"),
    ] {
        told.borrow_mut().clear();
        click(paper, name);
        press(paper, "x");
        click(paper, elsewhere);
        let told = told.borrow();
        assert!(told.len() == 2 && told[0].ends_with('x') && told[1] == then, "{told:?}");
    }
}

/// A half-typed rule would bring in every window that has the first letters in its title.
fn a_rule_is_saved_whole(paper: &MinimalSoftwareWindow, window: &ReixaWindow) {
    let told = listen(window);
    click(paper, (1060.0, 526.0));
    press(paper, "x");
    press(paper, "y");
    assert!(told.borrow().is_empty(), "{told:?}");
    click(paper, (520.0, 480.0));
    assert_eq!(*told.borrow(), ["rule 0 alacritty claudexy"]);
    told.borrow_mut().clear();
    let t = Rc::clone(&told);
    window.on_add_rule(move |app| t.borrow_mut().push(format!("new {app}")));
    click(paper, (1060.0, 488.0));
    press(paper, "z");
    let (position, delta_x) = (slint::LogicalPosition::new(970.0, 300.0), 0.0);
    paper.dispatch_event(WindowEvent::PointerScrolled { position, delta_x, delta_y: -1_000.0 });
    settle(paper);
    picture(paper, "rules-end-gl");
    click(paper, (970.0, 530.0));
    let told = told.borrow();
    assert!(told.len() == 2 && told[0].starts_with("rule 0 alacrittyz") && told[1] == "new ", "{told:?}");
    paper.dispatch_event(WindowEvent::PointerScrolled { position, delta_x, delta_y: 1_000.0 });
    settle(paper);
}

/// Tab goes to the layouts, the monitors and the cells, and Enter does what a click does.
fn the_keyboard_reaches_everything(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Picture {
    let told = listen(window);
    click(paper, (520.0, 480.0));
    let mut on_a_cell = None;
    for _ in 0..40 {
        press(paper, Key::Tab);
        if window.get_in_settings() {
            break;
        }
        paper.dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
        // with Shift a cell is chosen without opening its list
        press(paper, " ");
        paper.dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
        if on_a_cell.is_none() && told.borrow().iter().any(|t| t == "cell 1 0 1 true") {
            on_a_cell = Some(picture(paper, "keyboard-gl"));
        }
        window.set_in_settings(false);
    }
    let told = told.borrow();
    for wanted in ["open 0", "open 1", "add", "on B", "on D", "cell 1 0 0 true", "cell 2 1 0 true"] {
        assert!(told.iter().any(|t| t == wanted), "{wanted} in {told:?}");
    }
    assert!(!told.iter().any(|t| t == "on A"), "one grid for each monitor");
    on_a_cell.expect("a cell was reached")
}

/// The smallest window its panels allow, and Settings when the last change couldn't be saved.
fn small_and_unsaved(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> [Picture; 2] {
    paper.set_size(PhysicalSize { width: 820, height: 400 });
    settle(paper);
    let small = picture(paper, "smallest-gl");
    paper.set_size(SIZE);
    window.set_in_settings(true);
    window.set_message(reixa_ui_texts::not_saved(reixa_ui_texts::Language::Galician).into());
    settle(paper);
    let unsaved = picture(paper, "unsaved-gl");
    window.set_message("".into());
    window.set_in_settings(false);
    // the button reached last lets go of the keyboard
    click(paper, (520.0, 480.0));
    settle(paper);
    [small, unsaved]
}

/// The key page where it has the least room: it scrolls.
pub fn small_key_page(paper: &MinimalSoftwareWindow) -> Picture {
    paper.set_size(PhysicalSize { width: 560, height: 400 });
    settle(paper);
    let seen = picture(paper, "key-smallest-gl");
    paper.set_size(SIZE);
    settle(paper);
    seen
}
