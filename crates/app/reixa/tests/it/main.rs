/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:22.402719
+ Revised: 	2026/12/23 17:29:39.927246
*/

//! Draws the window without showing it. The pictures go to `target/pictures` to be looked at.

use std::rc::Rc;

use reixa::keeper::{Choice, Seated, Snapshot};
use reixa::view::{self, Chosen};
use reixa_layout::{Cell, Columns, Document, Grid, Layout, Panels, Rect, Rule, Theme};
use reixa_ui_shared::ReixaWindow;
use reixa_windows::monitors::MonitorInfo;
use slint::ComponentHandle as _;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{PhysicalSize, Rgb8Pixel};

const SIZE: PhysicalSize = PhysicalSize { width: 1140, height: 620 };

struct Paper(Rc<MinimalSoftwareWindow>);

impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(Rc::clone(&self.0) as Rc<dyn WindowAdapter>)
    }
}

fn monitor(name: &str, bounds: (i32, i32, i32, i32)) -> MonitorInfo {
    let area = (bounds.0, bounds.1, bounds.2, bounds.3 - 40);
    MonitorInfo { name: name.into(), bounds, area, primary: name == "B" }
}

fn desk() -> Snapshot {
    let mut left = Grid::new(1, "Terminals", "A", (3, 4));
    left.rules.push(Rule { app: "alacritty".into(), running: "claude".into(), ..Rule::default() });
    let mut tall = Grid::new(2, "Reading", "C", (2, 1));
    tall.move_row_line(0, 0.62);
    let monitors = vec![
        monitor("A", (-2560, 0, 0, 1440)),
        monitor("B", (0, 0, 2560, 1440)),
        monitor("C", (2560, -594, 4000, 1966)),
        monitor("D", (4000, -1362, 5440, 1198)),
    ];
    let mut cells = Vec::new();
    for (g, m) in [(&left, &monitors[0]), (&tall, &monitors[2])] {
        let area = Rect::new(m.area.0, m.area.1, m.area.2, m.area.3);
        cells.extend(g.cells().into_iter().map(|c| (g.id, c, g.rect(c, area, Columns::Normal))));
    }
    let titles = ["api", "web", "docs", "tests", "mobile", "a very long window title", "infra", "notes"];
    let seated = titles.iter().enumerate().map(|(i, t)| Seated {
        handle: i as isize + 1,
        grid: 1,
        cell: Cell { row: i / 4, col: i % 4 },
        title: (*t).into(),
        app: "alacritty.exe".into(),
    });
    let layouts = ["Work", "Evening"].map(|n| Layout { name: n.into(), ..Layout::default() });
    let mut document = Document { layouts: layouts.into(), ..Document::default() };
    document.layouts[0].grids = vec![left, tall];
    let seated: Vec<Seated> = seated.collect();
    let choices =
        seated.iter().map(|w| Choice { handle: w.handle, label: format!("{} (alacritty)", w.title) }).collect();
    Snapshot { document, monitors, seated, choices, cells, ..Snapshot::default() }
}

fn picture(paper: &MinimalSoftwareWindow, name: &str) -> Vec<Rgb8Pixel> {
    slint::platform::update_timers_and_animations();
    paper.request_redraw();
    let mut pixels = vec![Rgb8Pixel::default(); (SIZE.width * SIZE.height) as usize];
    paper.draw_if_needed(|r| {
        r.render(&mut pixels, SIZE.width as usize);
    });
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../target/pictures");
    std::fs::create_dir_all(folder).unwrap();
    image::save_buffer(format!("{folder}/{name}.png"), &bytes, SIZE.width, SIZE.height, image::ColorType::Rgb8)
        .unwrap();
    pixels
}

/// Opens the list on an empty cell and picks from it; the pick has to reach the program.
fn click_a_cell(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Vec<Rgb8Pixel> {
    let picked = Rc::new(std::cell::RefCell::new(None));
    let p = Rc::clone(&picked);
    window.on_fill_cell(move |handle| *p.borrow_mut() = Some(handle));
    let click = |x, y| {
        let (position, button) = (slint::LogicalPosition::new(x, y), PointerEventButton::Left);
        paper.dispatch_event(WindowEvent::PointerMoved { position });
        paper.dispatch_event(WindowEvent::PointerPressed { position, button });
        paper.dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    click(243.0, 368.0);
    let open = picture(paper, "list-gl");
    click(300.0, 420.0);
    assert!(picked.borrow().as_ref().is_some_and(|h| !h.is_empty()), "picked {picked:?}");
    open
}

/// Typing in the layout's name and clicking elsewhere saves it, once.
fn leave_the_name_box(paper: &MinimalSoftwareWindow, window: &ReixaWindow) {
    let names = Rc::new(std::cell::RefCell::new(Vec::new()));
    let n = Rc::clone(&names);
    window.on_rename_layout(move |name| n.borrow_mut().push(name.to_string()));
    let click = |x, y| {
        let (position, button) = (slint::LogicalPosition::new(x, y), PointerEventButton::Left);
        paper.dispatch_event(WindowEvent::PointerPressed { position, button });
        paper.dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    let press = |text: &str| {
        paper.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        paper.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
        slint::platform::update_timers_and_animations();
    };
    click(420.0, 25.0);
    press("x");
    click(420.0, 500.0);
    slint::platform::update_timers_and_animations();
    assert_eq!(*names.borrow(), ["Workx"], "a click on nothing");
    press("y");
    assert_eq!(names.borrow().len(), 1, "the box let go of the keyboard");
}

/// Slint takes one platform per process, so every state is drawn in one test.
#[test]
fn every_state_draws_differently() {
    let paper = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Paper(Rc::clone(&paper)))).unwrap();
    let window = ReixaWindow::new().unwrap();
    window.show().unwrap();
    paper.set_size(SIZE);
    let mut s = desk();
    let at = |row, col| Some(Cell { row, col });
    let chosen = Chosen { grid: 1, from: at(1, 1), to: at(1, 2) };
    s.document.settings.theme = Theme::Light;
    view::draw(&window, &s, chosen);
    let mut seen = vec![picture(&paper, "light")];
    s.document.settings.theme = Theme::Dark;
    view::draw(&window, &s, chosen);
    seen.push(picture(&paper, "dark"));
    slint::select_bundled_translation("gl").unwrap();
    seen.push(picture(&paper, "dark-gl"));
    seen.push(click_a_cell(&paper, &window));
    leave_the_name_box(&paper, &window);
    s.document.settings.panels.more = true;
    view::draw(&window, &s, Chosen { to: None, ..chosen });
    seen.push(picture(&paper, "more-gl"));
    window.set_in_settings(true);
    seen.push(picture(&paper, "settings-gl"));
    window.set_in_settings(false);
    slint::select_bundled_translation("").unwrap();
    s.document.settings.panels = Panels { left: false, right: false, more: false };
    s.document.layouts[0].hidden_monitors = vec!["B".into(), "C".into(), "D".into()];
    s.document.settings.theme = Theme::Light;
    view::draw(&window, &s, Chosen::default());
    seen.push(picture(&paper, "folded-one-monitor"));
    for (i, a) in seen.iter().enumerate() {
        assert!(seen[i + 1..].iter().all(|b| a != b), "picture {i} is drawn twice");
    }
}
