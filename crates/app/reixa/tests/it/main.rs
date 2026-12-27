/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:22.402719
+ Revised: 	2026/12/27 01:44:14.032947
*/

//! Draws the window without showing it. The pictures go to `target/pictures` to be looked at.

mod editing;
mod pages;

use std::cell::Cell as Changing;
use std::rc::Rc;
use std::time::Duration;

use reixa::about;
use reixa::keeper::{Choice, Seated, Snapshot};
use reixa::view::{self, Chosen};
use reixa_layout::{Cell, Columns, Document, Grid, Layout, Panels, Rect, Rule, Theme};
use reixa_ui_shared::{About, ReixaWindow, SettingsView};
use reixa_windows::monitors::MonitorInfo;
use slint::ComponentHandle as _;
use slint::Global as _;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, Platform, PlatformError, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{PhysicalSize, Rgb8Pixel};

const SIZE: PhysicalSize = PhysicalSize { width: 1140, height: 620 };

/// What a window drew.
type Picture = Vec<Rgb8Pixel>;

struct Paper(Rc<MinimalSoftwareWindow>);

thread_local! {
    /// The time the window believes in, so a moving picture can be drawn at a chosen moment.
    static CLOCK: Changing<Duration> = const { Changing::new(Duration::ZERO) };
}

impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(Rc::clone(&self.0) as Rc<dyn WindowAdapter>)
    }

    fn duration_since_start(&self) -> Duration {
        CLOCK.get()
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
    let mut seated: Vec<Seated> = seated.collect();
    // one more underneath, in the cell of "docs"
    seated.push(Seated { handle: 9, title: "log".into(), ..seated[2].clone() });
    let choices =
        seated.iter().map(|w| Choice { handle: w.handle, label: format!("{} (alacritty)", w.title) }).collect();
    Snapshot { document, monitors, seated, choices, cells, ..Snapshot::default() }
}

fn picture(paper: &MinimalSoftwareWindow, name: &str) -> Picture {
    slint::platform::update_timers_and_animations();
    paper.request_redraw();
    let size = paper.size();
    let mut pixels = vec![Rgb8Pixel::default(); (size.width * size.height) as usize];
    paper.draw_if_needed(|r| {
        r.render(&mut pixels, size.width as usize);
    });
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../target/pictures");
    std::fs::create_dir_all(folder).unwrap();
    image::save_buffer(format!("{folder}/{name}.png"), &bytes, size.width, size.height, image::ColorType::Rgb8)
        .unwrap();
    pixels
}

fn click(paper: &MinimalSoftwareWindow, (x, y): (f32, f32)) {
    let (position, button) = (slint::LogicalPosition::new(x, y), PointerEventButton::Left);
    paper.dispatch_event(WindowEvent::PointerMoved { position });
    paper.dispatch_event(WindowEvent::PointerPressed { position, button });
    paper.dispatch_event(WindowEvent::PointerReleased { position, button });
    slint::platform::update_timers_and_animations();
}

/// Lets a second go by, for what fades or slides.
fn settle(paper: &MinimalSoftwareWindow) {
    for _ in 0..4 {
        CLOCK.set(CLOCK.get() + Duration::from_millis(250));
        slint::platform::update_timers_and_animations();
    }
    paper.request_redraw();
}

/// Opens the list on an empty cell and picks from it; the pick has to reach the program.
fn click_a_cell(paper: &MinimalSoftwareWindow, window: &ReixaWindow) -> Picture {
    let picked = Rc::new(std::cell::RefCell::new(None));
    let p = Rc::clone(&picked);
    window.on_fill_cell(move |handle| *p.borrow_mut() = Some(handle));
    click(paper, (243.0, 368.0));
    let open = picture(paper, "list-gl");
    click(paper, (300.0, 420.0));
    assert!(picked.borrow().as_ref().is_some_and(|h| !h.is_empty()), "picked {picked:?}");
    open
}

/// Dragging a name to another cell tells the program whether the second key was held at the drop.
fn drag_a_name(paper: &MinimalSoftwareWindow, window: &ReixaWindow) {
    let drops = Rc::new(std::cell::RefCell::new(Vec::new()));
    let d = Rc::clone(&drops);
    window.on_carry(move |handle, _, _, swaps| d.borrow_mut().push((handle.to_string(), swaps)));
    let button = PointerEventButton::Left;
    let drag_with = |key: Option<Key>| {
        let press = |text: slint::SharedString| paper.dispatch_event(WindowEvent::KeyPressed { text });
        let release = |text: slint::SharedString| paper.dispatch_event(WindowEvent::KeyReleased { text });
        let [from, to] = [(243.0, 297.0), (291.0, 297.0)].map(|(x, y)| slint::LogicalPosition::new(x, y));
        paper.dispatch_event(WindowEvent::PointerMoved { position: from });
        paper.dispatch_event(WindowEvent::PointerPressed { position: from, button });
        paper.dispatch_event(WindowEvent::PointerMoved { position: to });
        key.into_iter().for_each(|k| press(k.into()));
        paper.dispatch_event(WindowEvent::PointerReleased { position: to, button });
        key.into_iter().for_each(|k| release(k.into()));
        slint::platform::update_timers_and_animations();
    };
    [None, Some(Key::Control), Some(Key::Shift)].into_iter().for_each(drag_with);
    let before = window.get_settings();
    window.set_settings(SettingsView { drag_key: 1, ..before.clone() });
    [Some(Key::Control), Some(Key::Shift)].into_iter().for_each(drag_with);
    window.set_settings(before);
    let expected = [false, true, false, false, true].map(|swaps| ("1".to_owned(), swaps));
    assert_eq!(*drops.borrow(), expected);
}

/// Typing in the layout's name and clicking elsewhere saves it, once.
fn leave_the_name_box(paper: &MinimalSoftwareWindow, window: &ReixaWindow) {
    let names = Rc::new(std::cell::RefCell::new(Vec::new()));
    let n = Rc::clone(&names);
    window.on_rename_layout(move |name| n.borrow_mut().push(name.to_string()));
    let press = |text: &str| {
        paper.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        paper.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
        slint::platform::update_timers_and_animations();
    };
    click(paper, (420.0, 25.0));
    press("x");
    click(paper, (420.0, 500.0));
    slint::platform::update_timers_and_animations();
    assert_eq!(*names.borrow(), ["Workx"], "a click on nothing");
    press("y");
    assert_eq!(names.borrow().len(), 1, "the box let go of the keyboard");
}

/// About: midday, sunset, night and dawn, both looks, the licence, and a narrow window.
fn walk_through_about(paper: &MinimalSoftwareWindow, window: &ReixaWindow, s: &mut Snapshot) -> Vec<Picture> {
    let start = CLOCK.get();
    let mut seen = Vec::new();
    for (name, ms) in [("midday", 0), ("sunset", 3200), ("night", 5250), ("dawn", 8400)] {
        CLOCK.set(start + Duration::from_millis(ms));
        seen.push(picture(paper, &format!("about-{name}-gl")));
    }
    CLOCK.set(start + Duration::from_secs(12));
    assert!(picture(paper, "about-midday-gl") == seen[0], "a day ends as it began");
    s.document.settings.theme = Theme::Light;
    view::draw(window, s, Chosen::default());
    settle(paper);
    seen.push(picture(paper, "about-light-gl"));
    click(paper, (970.0, 455.0));
    // the buttons fade from one look to the next
    settle(paper);
    seen.push(picture(paper, "licence-gl"));
    let (position, delta_x) = (slint::LogicalPosition::new(500.0, 300.0), 0.0);
    let to_the_end = WindowEvent::PointerScrolled { position, delta_x, delta_y: -1_000_000.0 };
    paper.dispatch_event(to_the_end);
    settle(paper);
    click(paper, (500.0, 580.0));
    settle(paper);
    seen.push(picture(paper, "third-party-gl"));
    click(paper, (970.0, 455.0));
    paper.set_size(PhysicalSize { width: 760, height: SIZE.height });
    seen.push(picture(paper, "about-narrow-gl"));
    paper.set_size(SIZE);
    s.document.settings.theme = Theme::Dark;
    view::draw(window, s, Chosen::default());
    seen
}

/// A click on a monitor in the small map takes it out of the layout.
fn click_the_map(paper: &MinimalSoftwareWindow, window: &ReixaWindow) {
    let asked = Rc::new(std::cell::RefCell::new(Vec::new()));
    let a = Rc::clone(&asked);
    window.on_show_monitor(move |name, on| a.borrow_mut().push((name.to_string(), on)));
    let map = window.get_choices();
    assert_eq!(slint::Model::row_count(&map), 4);
    click(paper, (40.0, 245.0));
    assert_eq!(*asked.borrow(), [("A".to_owned(), false)]);
}

#[test]
fn every_licence_can_be_read() {
    let all = about::others();
    assert!(all.len() > 50, "{} licences", all.len());
    for (name, used_by, text) in &all {
        assert!(!name.is_empty() && !used_by.is_empty() && text.len() > 200, "{name}: {used_by}");
    }
    assert!(all.iter().any(|(_, by, text)| *by == "Slint" && text.contains("Slint Royalty-free")));
}

/// Both panels folded with one monitor, then a layout without a grid.
fn one_monitor_and_none_yet(paper: &MinimalSoftwareWindow, window: &ReixaWindow, mut s: Snapshot) -> [Picture; 2] {
    s.document.settings.panels = Panels { left: false, right: false, more: false };
    s.document.layouts[0].hidden_monitors = vec!["B".into(), "C".into(), "D".into()];
    s.document.settings.theme = Theme::Light;
    view::draw(window, &s, Chosen::default());
    let folded = picture(paper, "folded-one-monitor");
    s.document.settings.panels = Panels { left: true, right: true, more: false };
    s.document.layouts[0].grids.clear();
    (s.cells, s.seated) = (Vec::new(), Vec::new());
    view::draw(window, &s, Chosen::default());
    [folded, picture(paper, "new-layout")]
}

/// The key page and the update bar, dark and then light.
fn new_pages(paper: &MinimalSoftwareWindow, window: &ReixaWindow, s: &mut Snapshot) -> Vec<Picture> {
    let mut seen = Vec::new();
    for (theme, look) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        s.document.settings.theme = theme;
        view::draw(window, s, Chosen::default());
        settle(paper);
        seen.extend(pages::update_bar(paper, window, look));
        seen.extend(pages::key_page(paper, window, look));
    }
    seen.push(editing::small_key_page(paper));
    seen.extend(pages::the_corner_of_the_key_page(paper, window));
    pages::licensed(window);
    settle(paper);
    seen.extend(pages::languages_in_settings(paper, window));
    seen
}

/// Slint takes one platform per process, so every state is drawn in one test.
#[test]
fn every_state_draws_differently() {
    let paper = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Paper(Rc::clone(&paper)))).unwrap();
    let window = ReixaWindow::new().unwrap();
    about::fill(&window);
    About::get(&window).set_moving(true);
    window.show().unwrap();
    paper.set_size(SIZE);
    slint::select_bundled_translation("").unwrap();
    let mut s = desk();
    let at = |row, col| Some(Cell { row, col });
    let chosen = Chosen { grid: 1, from: at(1, 1), to: at(1, 2) };
    s.document.settings.theme = Theme::Light;
    view::draw(&window, &s, chosen);
    let title = |i| slint::Model::row_data(&window.get_cells(), i).map(|c| c.title.to_string());
    assert_eq!((title(1), title(2)), (Some("web".into()), Some("(+1) docs".into())));
    let mut seen = vec![picture(&paper, "light")];
    s.document.settings.theme = Theme::Dark;
    view::draw(&window, &s, chosen);
    // the buttons fade from one look to the next
    settle(&paper);
    seen.push(picture(&paper, "dark"));
    slint::select_bundled_translation("gl").unwrap();
    seen.push(picture(&paper, "dark-gl"));
    seen.push(click_a_cell(&paper, &window));
    drag_a_name(&paper, &window);
    leave_the_name_box(&paper, &window);
    s.document.settings.panels.more = true;
    view::draw(&window, &s, Chosen { to: None, ..chosen });
    seen.push(picture(&paper, "more-gl"));
    click_the_map(&paper, &window);
    seen.extend(editing::type_and_tab(&paper, &window));
    window.set_in_settings(true);
    seen.extend(walk_through_about(&paper, &window, &mut s));
    window.set_in_settings(false);
    seen.extend(new_pages(&paper, &window, &mut s));
    slint::select_bundled_translation("").unwrap();
    seen.extend(one_monitor_and_none_yet(&paper, &window, s));
    for (i, a) in seen.iter().enumerate() {
        assert!(seen[i + 1..].iter().all(|b| a != b), "picture {i} is drawn twice");
    }
}
