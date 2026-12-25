/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/25 16:57:40.903027
+ Revised: 	2026/12/25 16:57:40.903027
*/

use reixa_layout::{Rect, WindowInfo};
use reixa_placement::{Handle, Monitor, Open, State};

use super::*;

/// One layout with a grid on a monitor, and what the keeper does with it.
struct Desk {
    document: Document,
    engine: Engine,
    history: History,
    open: Vec<Open>,
}

const fn at(row: usize, col: usize) -> Cell {
    Cell { row, col }
}

impl Desk {
    fn new(size: (usize, usize)) -> Self {
        let layout = Layout { name: "1".into(), grids: vec![Grid::new(1, "1", "m", size)], ..Layout::default() };
        let document = Document { layouts: vec![layout], ..Document::default() };
        Self { document, engine: Engine::default(), history: History::default(), open: Vec::new() }
    }

    fn change(&mut self, undo: Undo, edit: impl FnOnce(&mut Document)) {
        let (layouts, active) = (self.document.layouts.clone(), self.document.active);
        edit(&mut self.document);
        self.history.note(undo, layouts, active);
        self.step();
    }

    fn put(&mut self, handle: Handle, cell: Cell) {
        let info = WindowInfo { app: "term.exe".into(), title: handle.to_string(), running: Vec::new() };
        let window = Open { handle, info, frame: Rect::new(0, 0, 9, 9), state: State::Normal };
        self.engine.put(&mut self.document.layouts[0], &window, (1, cell));
        self.open.push(window);
        self.step();
    }

    fn undo(&mut self) {
        self.history.take_back(&mut self.document, &mut self.engine);
        self.step();
    }

    fn take_out(&mut self, handle: Handle) {
        self.engine.release(self.document.layout_mut().expect("a layout"), handle);
        self.history.let_go(&self.document, self.engine.released());
        self.step();
    }

    fn open_layout(&mut self, i: usize) {
        self.document.active = i;
        self.engine.clear();
        self.step();
    }

    fn step(&mut self) {
        let monitors = [Monitor { name: "m".into(), area: Rect::new(0, 0, 1000, 1000) }];
        self.engine.step(self.document.layout_mut().expect("a layout"), &monitors, &self.open);
    }

    fn cell(&self, handle: Handle) -> Option<Cell> {
        self.engine.seats().get(&handle).map(|s| s.cell)
    }
}

fn resize(rows: usize, cols: usize) -> impl FnOnce(&mut Document) {
    move |d| d.layouts[0].grids[0].resize(rows, cols)
}

#[test]
fn windows_put_in_since_the_change_stay_in() {
    let mut d = Desk::new((1, 2));
    d.change(Undo::Undoable, resize(2, 2));
    d.put(1, at(0, 1));
    d.put(2, at(1, 1));
    d.undo();
    assert_eq!(d.document.layouts[0].grids[0].rows.len(), 1);
    assert_eq!((d.cell(1), d.cell(2)), (Some(at(0, 1)), Some(at(0, 1))));
}

#[test]
fn a_window_taken_out_since_the_change_stays_out() {
    let mut d = Desk::new((1, 2));
    d.put(1, at(0, 0));
    d.change(Undo::Undoable, resize(1, 3));
    d.take_out(1);
    d.undo();
    assert_eq!((d.document.layouts[0].grids[0].cols.len(), d.cell(1)), (2, None));
}

#[test]
fn a_window_taken_out_stays_out_after_a_visit_to_another_layout() {
    let mut d = Desk::new((1, 2));
    d.put(1, at(0, 0));
    d.change(Undo::Undoable, |d| d.layouts[0].name = "Work".into());
    d.change(Undo::Undoable, |d| d.layouts.push(Layout::default()));
    d.take_out(1);
    d.open_layout(1);
    d.open_layout(0);
    d.undo();
    d.undo();
    assert_eq!((d.document.layouts[0].name.as_str(), d.cell(1)), ("1", None));
}

#[test]
fn undoing_an_added_layout_leaves_out_what_a_rule_would_bring() {
    let mut d = Desk::new((1, 2));
    d.document.layouts[0].grids[0].rules.push(reixa_layout::Rule { app: "term".into(), ..Default::default() });
    d.put(1, at(0, 0));
    d.change(Undo::Undoable, |d| d.layouts.push(Layout::default()));
    d.take_out(1);
    d.undo();
    assert_eq!((d.document.layouts.len(), d.cell(1)), (1, None));
}

#[test]
fn a_window_taken_out_is_forgotten_in_its_own_layout_only() {
    let mut d = Desk::new((1, 2));
    d.document.layouts.push(Layout { name: "2".into(), ..d.document.layouts[0].clone() });
    d.put(1, at(0, 0));
    d.document.layouts[1].grids[0].places = d.document.layouts[0].grids[0].places.clone();
    d.change(Undo::Undoable, |d| d.remove_layout(0));
    d.take_out(1);
    d.undo();
    let kept: Vec<usize> = d.document.layouts.iter().map(|l| l.grids[0].places.len()).collect();
    assert_eq!(kept, [1, 0]);
}

#[test]
fn a_change_that_moved_nothing_leaves_the_cells_as_they_are_now() {
    let mut d = Desk::new((1, 2));
    d.put(1, at(0, 0));
    d.change(Undo::Undoable, |d| d.layouts[0].grids[0].name = "Terminals".into());
    d.engine.move_to(&mut d.document.layouts[0], 1, (1, at(0, 1)));
    d.put(2, at(0, 0));
    d.undo();
    assert_eq!(d.document.layouts[0].grids[0].name, "1");
    assert_eq!((d.cell(1), d.cell(2)), (Some(at(0, 1)), Some(at(0, 0))));
}

#[test]
fn a_window_the_change_moved_goes_back() {
    let mut d = Desk::new((1, 2));
    d.put(1, at(0, 0));
    d.put(2, at(0, 1));
    d.change(Undo::Undoable, |d| d.layouts[0].grids[0].merge(at(0, 0), at(0, 1)));
    assert_eq!(d.cell(2), Some(at(0, 0)));
    d.undo();
    assert_eq!((d.cell(1), d.cell(2)), (Some(at(0, 0)), Some(at(0, 1))));
}

#[test]
fn undo_takes_back_an_added_layout_and_then_what_came_before() {
    let mut d = Desk::new((1, 1));
    d.change(Undo::Undoable, |d| d.layouts[0].name = "Work".into());
    d.change(Undo::Undoable, |d| {
        d.layouts.push(Layout::default());
        d.active = 1;
    });
    d.undo();
    assert_eq!((d.document.layouts.len(), d.document.active), (1, 0));
    assert_eq!(d.document.layouts[0].name, "Work");
    d.undo();
    assert_eq!(d.document.layouts[0].name, "1");
}

#[test]
fn a_removed_layout_comes_back_with_its_windows_and_the_others_keep_theirs() {
    let mut d = Desk::new((1, 2));
    d.document.layouts.push(Layout { name: "2".into(), ..d.document.layouts[0].clone() });
    d.put(1, at(0, 1));
    d.change(Undo::Undoable, |d| d.remove_layout(0));
    d.engine.clear();
    d.undo();
    let names: Vec<&str> = d.document.layouts.iter().map(|l| l.name.as_str()).collect();
    assert_eq!((names, d.document.active), (vec!["1", "2"], 0));
    assert_eq!((d.cell(1), d.document.layouts[1].grids[0].places.len()), (Some(at(0, 1)), 0));
}

#[test]
fn each_drag_of_a_line_is_undone_by_itself() {
    let mut d = Desk::new((1, 2));
    let drag = |share: f32| move |d: &mut Document| d.layouts[0].grids[0].move_col_line(0, share);
    let first = |d: &Desk| d.document.layouts[0].grids[0].cols[0];
    d.change(Undo::Run, drag(0.4));
    d.change(Undo::Run, drag(0.3));
    d.history.end_run();
    d.change(Undo::Run, drag(0.6));
    d.undo();
    assert!((first(&d) - 0.3).abs() < 0.001, "only the second drag");
    d.change(Undo::Run, drag(0.7));
    d.undo();
    assert!((first(&d) - 0.3).abs() < 0.001, "a drag after an undo is a step too");
    d.undo();
    assert!((first(&d) - 0.5).abs() < 0.001, "the whole first drag");
    assert!(d.history.is_empty());
}
