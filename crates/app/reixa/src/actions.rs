/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:20.425370
+ Revised: 	2026/12/27 01:44:13.926097
*/

//! What each button, box and drag in the window does.

use std::cell::RefCell;
use std::rc::Rc;

use reixa_layout::{Cell, Document, Grid, Layout, Panels, Rule, Shortcuts, Theme, WhenFull};
use reixa_ui_shared::{Languages, ReixaWindow, SettingsView};
use slint::ComponentHandle as _;

use crate::history::Undo;
use crate::keeper::{Keeper, Snapshot};
use crate::view::{self, Chosen, DRAG_KEYS, Frame, LANGUAGES};

/// What the window shows, and the way to change it.
pub struct Desk {
    pub keeper: Keeper,
    pub now: RefCell<Snapshot>,
    pub chosen: RefCell<Chosen>,
}

impl Desk {
    fn on_layout(&self, undo: Undo, edit: impl FnOnce(&mut Layout) + Send + 'static) {
        self.keeper.change(undo, move |d, _| {
            if let Some(layout) = d.layout_mut() {
                edit(layout);
            }
        });
    }

    /// Changes the chosen grid.
    fn on_grid(&self, undo: Undo, edit: impl FnOnce(&mut Grid) + Send + 'static) {
        let id = self.chosen.borrow().grid;
        self.on_layout(undo, move |l| {
            if let Some(g) = l.grid_mut(id) {
                edit(g);
            }
        });
    }

    fn frame(&self) -> Frame {
        Frame::around(&view::shown(&self.now.borrow()))
    }

    fn redraw(&self, window: &slint::Weak<ReixaWindow>) {
        if let Some(window) = window.upgrade() {
            view::draw(&window, &self.now.borrow(), *self.chosen.borrow());
        }
    }
}

const fn cell(row: i32, col: i32) -> Cell {
    Cell { row: row as usize, col: col as usize }
}

/// Connects the window to the desk.
pub fn connect(window: &ReixaWindow, desk: &Rc<Desk>) {
    connect_layouts(window, desk);
    connect_picture(window, desk);
    connect_drags(window, desk);
    connect_grid(window, desk);
    connect_rules(window, desk);
    let d = Rc::clone(desk);
    window.on_toggle_pause(move || d.keeper.toggle_pause());
    let d = Rc::clone(desk);
    window.on_undo(move || d.keeper.undo());
    let d = Rc::clone(desk);
    window.on_edit_settings(move |v| d.keeper.change(Undo::Not, move |doc, _| apply_settings(doc, &v)));
    let d = Rc::clone(desk);
    window.global::<Languages>().on_choose(move |i| {
        let Some(code) = LANGUAGES.get(i as usize) else { return };
        d.keeper.change(Undo::Not, |doc, _| (*code).clone_into(&mut doc.settings.language));
    });
    let d = Rc::clone(desk);
    window.on_fold(move |left, right| {
        d.keeper.change(Undo::Not, move |doc, _| {
            doc.settings.panels = Panels { left, right, ..doc.settings.panels };
        });
    });
    let d = Rc::clone(desk);
    window.on_open_more(move |more| {
        d.keeper.change(Undo::Not, move |doc, _| doc.settings.panels.more = more);
    });
}

fn connect_layouts(window: &ReixaWindow, desk: &Rc<Desk>) {
    let (d, w) = (Rc::clone(desk), window.as_weak());
    window.on_open_layout(move |i| {
        d.chosen.take();
        d.keeper.change(Undo::Not, move |doc, _| doc.active = i as usize);
        d.redraw(&w);
    });
    let d = Rc::clone(desk);
    window.on_add_layout(move || {
        d.chosen.take();
        d.keeper.change(Undo::Undoable, |doc, _| {
            let name = (doc.layouts.len() + 1).to_string();
            doc.layouts.push(Layout { name, ..Layout::default() });
            doc.active = doc.layouts.len() - 1;
        });
    });
    let d = Rc::clone(desk);
    window.on_rename_layout(move |name| {
        let name = name.trim().to_owned();
        if !name.is_empty() {
            d.on_layout(Undo::Undoable, move |l| l.name = name);
        }
    });
    let d = Rc::clone(desk);
    window.on_remove_layout(move || {
        d.chosen.take();
        d.keeper.change(Undo::Undoable, |doc, engine| {
            doc.remove_layout(doc.active);
            engine.clear();
        });
    });
    let d = Rc::clone(desk);
    window.on_show_monitor(move |name, show| {
        d.on_layout(Undo::Undoable, move |l| {
            l.hidden_monitors.retain(|m| *m != name.as_str());
            if !show {
                l.hidden_monitors.push(name.into());
            }
        });
    });
}

fn connect_picture(window: &ReixaWindow, desk: &Rc<Desk>) {
    let d = Rc::clone(desk);
    window.on_add_grid(move |monitor| {
        let id = d.now.borrow().document.layout().map_or(1, Layout::next_grid_id);
        *d.chosen.borrow_mut() = Chosen { grid: id, ..Chosen::default() };
        d.on_layout(Undo::Undoable, move |l| {
            l.hidden_monitors.retain(|m| *m != monitor.as_str());
            l.grids.push(Grid::new(id, &id.to_string(), &monitor, (1, 1)));
        });
    });
    let (d, w) = (Rc::clone(desk), window.as_weak());
    window.on_choose(move |grid, row, col, more| {
        let (grid, at) = (grid as u32, cell(row, col));
        let before = *d.chosen.borrow();
        let goes_on = more && before.grid == grid && before.from.is_some();
        let (from, to) = if goes_on { (before.from, Some(at)) } else { (Some(at), None) };
        *d.chosen.borrow_mut() = Chosen { grid, from, to };
        d.redraw(&w);
    });
    let d = Rc::clone(desk);
    window.on_split(move |grid, row, col| {
        d.on_layout(Undo::Undoable, move |l| {
            if let Some(g) = l.grid_mut(grid as u32) {
                g.split(cell(row, col));
            }
        });
    });
}

fn connect_drags(window: &ReixaWindow, desk: &Rc<Desk>) {
    let d = Rc::clone(desk);
    window.on_carry(move |handle, x, y, swaps| {
        let (Ok(handle), at) = (handle.parse(), d.frame().desktop(x, y)) else { return };
        let at = reixa_layout::Point { x: at.0, y: at.1 };
        let target = d.now.borrow().cells.iter().find(|c| c.2.contains(at)).map(|c| (c.0, c.1));
        let Some(target) = target else { return };
        if swaps { d.keeper.swap(target, handle) } else { d.keeper.fill(target, Some(handle)) }
    });
    let d = Rc::clone(desk);
    window.on_move_line(move |grid, upright, line, x, y| {
        let at = d.frame().desktop(x, y);
        let now = d.now.borrow();
        let grid = now.document.layout().and_then(|l| l.grid(grid as u32));
        let Some((id, area)) = grid.and_then(|g| Some((g.id, view::area(g, &now)?))) else { return };
        let across = (at.0 - area.left) as f32 / area.width() as f32;
        let down = (at.1 - area.top) as f32 / area.height() as f32;
        d.on_layout(Undo::Run, move |l| match (l.grid_mut(id), upright) {
            (Some(g), true) => g.move_col_line(line as usize, across),
            (Some(g), false) => g.move_row_line(line as usize, down),
            (None, _) => {}
        });
    });
    let d = Rc::clone(desk);
    window.on_drop_line(move || d.keeper.end_run());
}

fn connect_grid(window: &ReixaWindow, desk: &Rc<Desk>) {
    let d = Rc::clone(desk);
    window.on_fill_cell(move |handle| {
        let Chosen { grid, from: Some(cell), .. } = *d.chosen.borrow() else { return };
        d.keeper.fill((grid, cell), handle.parse().ok());
    });
    let d = Rc::clone(desk);
    window.on_empty_grid(move || d.keeper.empty(d.chosen.borrow().grid));
    let d = Rc::clone(desk);
    window.on_rename_grid(move |name| d.on_grid(Undo::Undoable, move |g| g.name = name.into()));
    let d = Rc::clone(desk);
    window.on_resize_grid(move |rows, cols| {
        d.on_grid(Undo::Undoable, move |g| g.resize(rows as usize, cols as usize));
    });
    let d = Rc::clone(desk);
    window.on_move_grid(move |i| {
        let monitor = d.now.borrow().monitors.get(i as usize).map(|m| m.name.clone());
        let (id, Some(monitor)) = (d.chosen.borrow().grid, monitor) else { return };
        d.on_layout(Undo::Undoable, move |l| l.move_grid(id, &monitor));
    });
    let d = Rc::clone(desk);
    window.on_set_when_full(move |i| {
        let when = [WhenFull::AddColumn, WhenFull::LeaveAlone, WhenFull::Stack].get(i as usize).copied();
        d.on_grid(Undo::Undoable, move |g| g.when_full = when.unwrap_or_default());
    });
    let d = Rc::clone(desk);
    window.on_merge(move || {
        let Some(span) = d.chosen.borrow().span() else { return };
        let to = Cell { row: span.at.row + span.rows - 1, col: span.at.col + span.cols - 1 };
        d.on_grid(Undo::Undoable, move |g| g.merge(span.at, to));
        let mut chosen = d.chosen.borrow_mut();
        (chosen.from, chosen.to) = (Some(span.at), None);
    });
    let d = Rc::clone(desk);
    window.on_remove_grid(move || {
        let id = d.chosen.take().grid;
        d.on_layout(Undo::Undoable, move |l| l.grids.retain(|g| g.id != id));
    });
}

fn connect_rules(window: &ReixaWindow, desk: &Rc<Desk>) {
    let d = Rc::clone(desk);
    window.on_add_rule(move |app| {
        d.on_grid(Undo::Undoable, move |g| g.rules.push(Rule { app: app.into(), ..Rule::default() }));
    });
    let d = Rc::clone(desk);
    window.on_set_rule(move |i, r| {
        d.on_grid(Undo::Undoable, move |g| {
            if let Some(rule) = g.rules.get_mut(i as usize) {
                *rule = Rule { app: r.app.into(), title: r.title.into(), running: r.running.into() };
            }
        });
    });
    let d = Rc::clone(desk);
    window.on_remove_rule(move |i| {
        d.on_grid(Undo::Undoable, move |g| {
            if (i as usize) < g.rules.len() {
                g.rules.remove(i as usize);
            }
        });
    });
}

fn apply_settings(doc: &mut Document, v: &SettingsView) {
    let s = &mut doc.settings;
    s.theme = [Theme::System, Theme::Light, Theme::Dark].get(v.theme as usize).copied().unwrap_or_default();
    s.drag_key = DRAG_KEYS.get(v.drag_key as usize).copied().unwrap_or_default();
    s.start_with_windows = v.start_with_windows;
    let text = |t: &slint::SharedString| t.trim().to_owned();
    s.shortcuts = Shortcuts { pause: text(&v.pause), next_layout: text(&v.next_layout), next_cell: text(&v.next_cell) };
}
