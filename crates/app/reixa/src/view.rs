/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:22.022152
+ Revised: 	2026/12/27 01:44:13.979700
*/

//! Turns what the keeper knows into what the window draws.

use reixa_layout::{Cell, DragKey, Grid, Rect, Settings, Span, Theme, WhenFull, same_program};
use reixa_ui_shared::{
    CellView, GridView, Languages, LineView, MonitorChoice, MonitorView, ReixaWindow, RuleView, SettingsView,
};
use reixa_windows::monitors::MonitorInfo;
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use crate::keeper::Snapshot;

/// In the order of the list in the settings.
pub const DRAG_KEYS: [DragKey; 4] = [DragKey::Shift, DragKey::Ctrl, DragKey::Alt, DragKey::None];
/// In the order of the list of languages.
pub const LANGUAGES: [&str; 2] = ["en", "gl"];

/// What the user has clicked in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub grid: u32,
    pub from: Option<Cell>,
    pub to: Option<Cell>,
}

impl Chosen {
    pub fn span(&self) -> Option<Span> {
        Some(Span::between(self.from?, self.to.or(self.from)?))
    }
}

/// The part of the desktop the picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame(pub Rect);

impl Frame {
    /// Around the monitors that are shown.
    pub fn around(shown: &[&MonitorInfo]) -> Self {
        let edge = |pick: fn(&MonitorInfo) -> i32| shown.iter().map(move |m| pick(m));
        Self(Rect::new(
            edge(|m| m.bounds.0).min().unwrap_or(0),
            edge(|m| m.bounds.1).min().unwrap_or(0),
            edge(|m| m.bounds.2).max().unwrap_or(1),
            edge(|m| m.bounds.3).max().unwrap_or(1),
        ))
    }

    /// Left, top, width and height as shares of the picture.
    fn share(&self, r: Rect) -> (f32, f32, f32, f32) {
        let (w, h) = (self.0.width() as f32, self.0.height() as f32);
        let (x, y) = ((r.left - self.0.left) as f32 / w, (r.top - self.0.top) as f32 / h);
        (x, y, r.width() as f32 / w, r.height() as f32 / h)
    }

    /// A share of the picture as a place on the desktop.
    pub fn desktop(&self, x: f32, y: f32) -> (i32, i32) {
        let at = |from: i32, size: i32, share: f32| from + (size as f32 * share) as i32;
        (at(self.0.left, self.0.width(), x), at(self.0.top, self.0.height(), y))
    }
}

/// The monitors in the picture: all but the hidden ones; all when every one is hidden.
pub fn shown(s: &Snapshot) -> Vec<&MonitorInfo> {
    let hidden = s.document.layout().map(|l| l.hidden_monitors.as_slice()).unwrap_or_default();
    let shown: Vec<_> = s.monitors.iter().filter(|m| !hidden.contains(&m.name)).collect();
    if shown.is_empty() { s.monitors.iter().collect() } else { shown }
}

pub fn draw(window: &ReixaWindow, s: &Snapshot, chosen: Chosen) {
    let settings = &s.document.settings;
    window.set_theme(theme_number(settings.theme));
    let names = s.document.layouts.iter().map(|l| l.name.as_str().into()).collect();
    refresh(&window.get_layouts(), names, |m| window.set_layouts(m));
    window.set_active(s.document.active as i32);
    window.set_paused(s.paused);
    window.set_can_undo(s.can_undo);
    window.set_left_panel(settings.panels.left);
    window.set_right_panel(settings.panels.right);
    window.set_more_options(settings.panels.more);
    let unsaved =
        s.save_error.as_ref().map(|_| reixa_ui_texts::not_saved(crate::language::of(&s.document.settings.language)));
    window.set_message(unsaved.unwrap_or_default().into());
    window.set_settings(settings_view(settings, &s.refused));
    let code = crate::language::of(&settings.language).code();
    let current = LANGUAGES.iter().position(|l| *l == code).unwrap_or(0);
    window.global::<Languages>().set_current(current as i32);
    draw_picture(window, s, chosen);
    draw_grid(window, s, chosen);
}

fn draw_picture(window: &ReixaWindow, s: &Snapshot, chosen: Chosen) {
    let Some(layout) = s.document.layout() else { return };
    let shown = shown(s);
    let frame = Frame::around(&shown);
    window.set_aspect(frame.0.width() as f32 / frame.0.height() as f32);
    draw_map(window, s, &layout.hidden_monitors);
    let labels: Vec<SharedString> = s.monitors.iter().enumerate().map(|(i, m)| label(i, m)).collect();
    if !slint::Model::iter(&window.get_monitor_labels()).eq(labels.iter().cloned()) {
        window.set_monitor_labels(list(labels));
    }
    let place = |m: &MonitorInfo| s.monitors.iter().position(|o| o.name == m.name).unwrap_or(0);
    let monitors = shown.iter().map(|m| {
        let (x, y, w, h) = frame.share(Rect::new(m.bounds.0, m.bounds.1, m.bounds.2, m.bounds.3));
        let has_grid = layout.grids.iter().any(|g| g.monitor == m.name);
        MonitorView { name: m.name.as_str().into(), label: label(place(m), m), x, y, w, h, has_grid }
    });
    refresh(&window.get_monitors(), monitors.collect(), |m| window.set_monitors(m));
    let visible = |id: u32| layout.grid(id).is_some_and(|g| shown.iter().any(|m| m.name == g.monitor));
    let cells = s.cells.iter().filter(|c| visible(c.0));
    let cells = cells.map(|c| cell_view(s, frame, (*c, chosen))).collect();
    refresh(&window.get_cells(), cells, |m| window.set_cells(m));
    let lines = layout.grids.iter().filter(|g| visible(g.id)).flat_map(|g| lines(g, s, frame));
    refresh(&window.get_lines(), lines.collect(), |m| window.set_lines(m));
}

/// Every monitor where it stands, also the ones the layout leaves alone.
fn draw_map(window: &ReixaWindow, s: &Snapshot, hidden: &[String]) {
    let desk = Frame::around(&s.monitors.iter().collect::<Vec<_>>());
    window.set_desk_aspect(desk.0.width() as f32 / desk.0.height() as f32);
    let choices = s.monitors.iter().enumerate().map(|(i, m)| {
        let (x, y, w, h) = desk.share(Rect::new(m.bounds.0, m.bounds.1, m.bounds.2, m.bounds.3));
        let shown = !hidden.contains(&m.name);
        MonitorChoice { name: m.name.as_str().into(), label: label(i, m), number: i as i32 + 1, shown, x, y, w, h }
    });
    let choices: Vec<MonitorChoice> = choices.collect();
    // only when they change, so the one under the pointer stays the same
    if !slint::Model::iter(&window.get_choices()).eq(choices.iter().cloned()) {
        window.set_choices(list(choices));
    }
}

fn cell_view(s: &Snapshot, frame: Frame, ((grid, cell, rect), chosen): ((u32, Cell, Rect), Chosen)) -> CellView {
    let (x, y, w, h) = frame.share(rect);
    let mut here = s.seated.iter().filter(|w| w.grid == grid && w.cell == cell);
    let seated = here.next();
    let under = here.count();
    let title = seated.map(|w| if w.title.is_empty() { &w.app } else { &w.title });
    // the number first, because a small cell cuts the end off
    let title = title.map(|t| if under > 0 { format!("(+{under}) {t}") } else { t.clone() });
    CellView {
        grid: grid as i32,
        row: cell.row as i32,
        col: cell.col as i32,
        title: title.map(SharedString::from).unwrap_or_default(),
        handle: seated.map(|w| w.handle.to_string().into()).unwrap_or_default(),
        choice: seated.and_then(|w| s.choices.iter().position(|c| c.handle == w.handle)).map_or(0, |i| i as i32 + 1),
        chosen: chosen.grid == grid && chosen.span().is_some_and(|s| s.contains(cell)),
        x,
        y,
        w,
        h,
    }
}

/// The lines between rows and between columns. While the extra column is there the columns can't be dragged.
fn lines(g: &Grid, s: &Snapshot, frame: Frame) -> Vec<LineView> {
    let Some(area) = area(g, s) else { return Vec::new() };
    let (x, y, w, h) = frame.share(area);
    let extra = s.cells.iter().any(|(id, c, _)| *id == g.id && c.col >= g.cols.len());
    let up_to = |tracks: &[f32], i: usize| tracks[..=i].iter().sum::<f32>();
    let line = |upright, i: usize, x, y, length| LineView { grid: g.id as i32, upright, index: i as i32, x, y, length };
    let cols = (0..g.cols.len() - 1).filter(|_| !extra).map(|i| line(true, i, x + w * up_to(&g.cols, i), y, h));
    let rows = (0..g.rows.len() - 1).map(|i| line(false, i, x, y + h * up_to(&g.rows, i), w));
    cols.chain(rows).collect()
}

/// The usable part of the grid's monitor.
pub fn area(g: &Grid, s: &Snapshot) -> Option<Rect> {
    s.monitors.iter().find(|m| m.name == g.monitor).map(|m| Rect::new(m.area.0, m.area.1, m.area.2, m.area.3))
}

fn draw_grid(window: &ReixaWindow, s: &Snapshot, chosen: Chosen) {
    let Some(g) = s.document.layout().and_then(|l| l.grid(chosen.grid)) else {
        return window.set_grid(GridView::default());
    };
    let seated = s.seated.iter().find(|w| w.grid == g.id && Some(w.cell) == chosen.from);
    let app = seated.map(|w| w.app.as_str());
    let choice = seated.and_then(|w| s.choices.iter().position(|c| c.handle == w.handle));
    draw_choices(window, s);
    let view = GridView {
        id: g.id as i32,
        name: g.name.as_str().into(),
        rows: g.rows.len() as i32,
        cols: g.cols.len() as i32,
        when_full: match g.when_full {
            WhenFull::AddColumn => 0,
            WhenFull::LeaveAlone => 1,
            WhenFull::Stack => 2,
        },
        monitor: s.monitors.iter().position(|m| m.name == g.monitor).map_or(-1, |i| i as i32),
        has_cell: chosen.from.is_some(),
        choice: choice.map_or(0, |i| i as i32 + 1),
        can_merge: chosen.span().is_some_and(|s| s.rows * s.cols > 1 && g.holds(&s)),
        app: app.filter(|a| !g.rules.iter().any(|r| same_program(&r.app, a))).unwrap_or_default().into(),
    };
    if window.get_grid() != view {
        window.set_grid(view);
    }
    let rules = g.rules.iter();
    let rules: Vec<RuleView> = rules
        .map(|r| RuleView {
            app: r.app.as_str().into(),
            title: r.title.as_str().into(),
            running: r.running.as_str().into(),
        })
        .collect();
    refresh(&window.get_rules(), rules, |m| window.set_rules(m));
}

/// The windows a cell can be given; set only when they change, so an open list stays open.
fn draw_choices(window: &ReixaWindow, s: &Snapshot) {
    use slint::Model as _;
    let handles: Vec<SharedString> = s.choices.iter().map(|c| slint::format!("{}", c.handle)).collect();
    let titles = s.choices.iter().map(|c| c.label.as_str().into());
    let labels: Vec<SharedString> = [window.get_empty_label()].into_iter().chain(titles).collect();
    if !window.get_choice_handles().iter().eq(handles.iter().cloned()) {
        window.set_choice_handles(list(handles));
    }
    if !window.get_choice_labels().iter().eq(labels.iter().cloned()) {
        window.set_choice_labels(list(labels));
    }
}

/// Changes only the rows that differ, so what the user is typing in, dragging or has reached with Tab stays; `replace`
/// takes the whole list when its length changes.
fn refresh<T: Clone + PartialEq + 'static>(model: &ModelRc<T>, new: Vec<T>, replace: impl FnOnce(ModelRc<T>)) {
    use slint::Model as _;
    if model.row_count() != new.len() {
        return replace(list(new));
    }
    for (i, row) in new.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

fn settings_view(s: &Settings, refused: &[String]) -> SettingsView {
    SettingsView {
        theme: theme_number(s.theme),
        drag_key: DRAG_KEYS.iter().position(|k| *k == s.drag_key).unwrap_or(0) as i32,
        start_with_windows: s.start_with_windows,
        pause: s.shortcuts.pause.as_str().into(),
        next_layout: s.shortcuts.next_layout.as_str().into(),
        next_cell: s.shortcuts.next_cell.as_str().into(),
        problem: refused.join(", ").into(),
    }
}

const fn theme_number(t: Theme) -> i32 {
    match t {
        Theme::System => 0,
        Theme::Light => 1,
        Theme::Dark => 2,
    }
}

/// The number the user sees in the picture, and the size.
fn label(i: usize, m: &MonitorInfo) -> SharedString {
    let (w, h) = (m.bounds.2 - m.bounds.0, m.bounds.3 - m.bounds.1);
    slint::format!("{} · {w} × {h}", i + 1)
}

pub fn list<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}
