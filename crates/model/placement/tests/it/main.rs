/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.802838
+ Revised: 	2026/12/25 16:57:41.551992
*/

use reixa_layout::{Cell, Grid, Layout, Point, Rect, Rule, WhenFull, WindowInfo};
use reixa_placement::{Dropped, Engine, Handle, Monitor, Open, SeatedBy, State};

/// A desktop that does what the engine asks.
struct Desk {
    engine: Engine,
    layout: Layout,
    monitors: Vec<Monitor>,
    open: Vec<Open>,
}

const fn at(row: usize, col: usize) -> Cell {
    Cell { row, col }
}

impl Desk {
    fn new(rules: &[&str]) -> Self {
        let mut grid = Grid::new(1, "Terminals", "left", (2, 2));
        grid.rules = rules.iter().map(|a| Rule { app: (*a).into(), ..Rule::default() }).collect();
        let layout = Layout { grids: vec![grid], ..Layout::default() };
        let monitors = vec![Monitor { name: "left".into(), area: Rect::new(0, 0, 1000, 1000) }];
        Self { engine: Engine::default(), layout, monitors, open: vec![] }
    }
    fn open(&mut self, handle: Handle, app: &str, title: &str) {
        let info = WindowInfo { app: app.into(), title: title.into(), running: vec![] };
        let frame = Rect::new(2000 + handle as i32, 10, 2300, 300);
        self.open.push(Open { handle, info, frame, state: State::Normal });
    }
    fn close(&mut self, handle: Handle) {
        self.open.retain(|w| w.handle != handle);
        self.step();
    }
    fn step(&mut self) -> usize {
        let moves = self.engine.step(&mut self.layout, &self.monitors, &self.open);
        for m in &moves {
            self.window(m.handle).frame = m.to;
        }
        moves.len()
    }
    fn window(&mut self, h: Handle) -> &mut Open {
        self.open.iter_mut().find(|w| w.handle == h).expect("open")
    }
    fn drop_at(&mut self, h: Handle, (x, y): (i32, i32), how: Dropped) {
        let w = self.window(h).clone();
        self.engine.dropped(&mut self.layout, &self.monitors, (&w, Point { x, y }, how));
        self.step();
    }
    fn swap(&mut self, h: Handle, (row, col): (usize, usize)) {
        let target = (1, at(row, col));
        self.swap_with(h, self.engine.top(target), target);
    }
    fn swap_with(&mut self, h: Handle, other: Option<Handle>, target: (u32, Cell)) {
        let w = self.window(h).clone();
        self.engine.swap(&mut self.layout, &self.monitors, (&w, other, target));
        self.step();
    }
    fn cell(&self, h: Handle) -> Option<Cell> {
        self.engine.seats().get(&h).map(|s| s.cell)
    }
}

#[test]
fn without_rules_nothing_joins_until_it_is_dropped_to_pin() {
    let mut d = Desk::new(&[]);
    d.open(1, "chrome.exe", "Mail");
    assert_eq!(d.step(), 0);
    d.drop_at(1, (700, 200), Dropped::Plain);
    assert_eq!(d.cell(1), None);
    d.drop_at(1, (700, 200), Dropped::ToPin);
    assert_eq!((d.cell(1), d.window(1).frame), (Some(at(0, 1)), Rect::new(500, 0, 1000, 500)));
}

#[test]
fn a_moved_window_returns_but_not_while_busy() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.step();
    d.window(1).frame = Rect::new(5, 5, 400, 400);
    d.window(1).state = State::Busy;
    assert_eq!(d.step(), 0);
    d.window(1).state = State::Normal;
    assert_eq!(d.step(), 1);
    assert_eq!(d.window(1).frame, Rect::new(0, 0, 500, 500));
    assert_eq!(d.step(), 0);
}

#[test]
fn moving_to_a_taken_cell_swaps_and_the_places_follow() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.open(2, "term.exe", "api");
    d.step();
    d.engine.move_to(&mut d.layout, 1, (1, at(0, 1)));
    d.step();
    assert_eq!((d.cell(1), d.cell(2)), (Some(at(0, 1)), Some(at(0, 0))));
    d.close(1);
    d.close(2);
    d.open(3, "term.exe", "web");
    d.step();
    assert_eq!(d.cell(3), Some(at(0, 1)));
}

#[test]
fn a_window_named_late_goes_back_to_its_old_cell() {
    let mut d = Desk::new(&["term"]);
    for (h, t) in [(1, "web"), (2, "api")] {
        d.open(h, "term.exe", t);
    }
    d.step();
    d.close(2);
    d.open(3, "term.exe", "");
    d.step();
    assert_eq!(d.cell(3), Some(at(1, 0)), "an expected window's cell is kept while others are free");
    d.window(3).info.title = "api".into();
    d.step();
    assert_eq!(d.cell(3), Some(at(0, 1)));
}

#[test]
fn a_window_with_a_known_title_does_not_join_by_itself() {
    let mut d = Desk::new(&[]);
    d.open(1, "chrome.exe", "New tab");
    d.drop_at(1, (200, 700), Dropped::ToPin);
    d.open(2, "chrome.exe", "New tab");
    d.close(1);
    d.open(3, "chrome.exe", "New tab");
    d.step();
    assert_eq!((d.cell(2), d.cell(3)), (None, None));
}

#[test]
fn the_same_window_is_held_again_after_a_restart() {
    let mut d = Desk::new(&[]);
    d.open(1, "chrome.exe", "Mail");
    d.drop_at(1, (200, 700), Dropped::ToPin);
    d.engine = Engine::default();
    d.window(1).info.title = "Maps".into();
    d.step();
    assert_eq!((d.cell(1), d.engine.seats()[&1].by), (Some(at(1, 0)), SeatedBy::Hand));
}

#[test]
fn a_plain_drag_takes_a_window_out_but_a_slip_in_its_cell_does_not() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.open(2, "term.exe", "api");
    d.step();
    d.window(1).frame = Rect::new(30, 30, 530, 530);
    d.drop_at(1, (100, 40), Dropped::Plain);
    assert_eq!((d.cell(1), d.window(1).frame), (Some(at(0, 0)), Rect::new(0, 0, 500, 500)));
    let free = Rect::new(600, 100, 1100, 600);
    d.window(1).frame = free;
    d.drop_at(1, (700, 110), Dropped::Plain);
    assert_eq!((d.cell(1), d.cell(2), d.window(1).frame), (None, Some(at(0, 1)), free));
    d.step();
    assert_eq!(d.cell(1), None, "a rule doesn't fetch it back");
}

#[test]
fn dropping_on_a_taken_cell_settles_on_top_and_the_other_stays() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.open(2, "term.exe", "api");
    d.step();
    d.open(3, "chrome.exe", "Mail");
    d.drop_at(3, (100, 100), Dropped::ToPin);
    assert_eq!((d.cell(3), d.cell(1), d.engine.top((1, at(0, 0)))), (Some(at(0, 0)), Some(at(0, 0)), Some(3)));
    d.drop_at(2, (100, 100), Dropped::ToPin);
    assert_eq!((d.cell(2), d.cell(1), d.engine.top((1, at(0, 0)))), (Some(at(0, 0)), Some(at(0, 0)), Some(2)));
    let cell = Rect::new(0, 0, 500, 500);
    assert!((1..=3).all(|h| d.window(h).frame == cell), "{:?}", d.open);
}

#[test]
fn dropping_on_a_taken_cell_of_a_full_grid_does_not_expand_it() {
    let mut d = Desk::new(&[]);
    for (h, at) in [(1, (100, 100)), (2, (700, 100)), (3, (100, 700)), (4, (700, 700)), (5, (100, 100))] {
        d.open(h, "term.exe", "web");
        d.drop_at(h, at, Dropped::ToPin);
    }
    assert_eq!((d.cell(5), d.cell(1)), (Some(at(0, 0)), Some(at(0, 0))));
    assert_eq!(d.window(4).frame, Rect::new(500, 500, 1000, 1000));
    d.drop_at(5, (700, 700), Dropped::Plain);
    assert_eq!((d.cell(5), d.cell(1)), (None, Some(at(0, 0))), "the one underneath keeps the cell");
}

#[test]
fn a_window_moved_to_a_stack_changes_places_with_the_top_one() {
    let mut d = Desk::new(&[]);
    for (h, at) in [(1, (700, 100)), (2, (100, 100)), (3, (100, 100))] {
        d.open(h, "term.exe", "web");
        d.drop_at(h, at, Dropped::ToPin);
    }
    d.engine.move_to(&mut d.layout, 1, (1, at(0, 0)));
    assert_eq!((d.cell(1), d.cell(2), d.cell(3)), (Some(at(0, 0)), Some(at(0, 0)), Some(at(0, 1))));
    assert_eq!(d.engine.top((1, at(0, 0))), Some(1));
}

#[test]
fn swapping_changes_places_with_the_top_one_and_only_with_it() {
    let mut d = Desk::new(&[]);
    for (h, at) in [(1, (100, 100)), (2, (100, 100)), (3, (700, 100)), (4, (700, 100))] {
        d.open(h, "term.exe", "web");
        d.drop_at(h, at, Dropped::ToPin);
    }
    d.swap(4, (0, 0));
    assert_eq!((d.engine.stack((1, at(0, 0))), d.engine.stack((1, at(0, 1)))), (vec![4, 1], vec![2, 3]));
    d.swap(4, (0, 0));
    assert_eq!(d.engine.stack((1, at(0, 0))), [4, 1], "its own cell");
    d.engine = Engine::default();
    d.step();
    assert_eq!((d.engine.stack((1, at(0, 0))), d.engine.stack((1, at(0, 1)))), (vec![4, 1], vec![2, 3]));
}

#[test]
fn swapping_in_a_new_window_uses_a_free_cell_and_never_grows_the_grid() {
    let mut d = Desk::new(&[]);
    for h in 1..=5 {
        d.open(h, "term.exe", "web");
        d.swap(h, (0, 0));
    }
    let cells = [d.cell(1), d.cell(2), d.cell(3)];
    assert_eq!(cells, [Some(at(0, 1)), Some(at(1, 0)), Some(at(1, 1))]);
    assert_eq!(d.engine.stack((1, at(0, 0))), [5, 4], "no room: it stays underneath");
    assert_eq!(d.window(5).frame, Rect::new(0, 0, 500, 500));
}

#[test]
fn swapping_takes_the_window_in_front_and_skips_a_missing_monitor() {
    let mut d = Desk::new(&[]);
    d.layout.grids.push(Grid::new(2, "Web", "right", (1, 1)));
    let right = Monitor { name: "right".into(), area: Rect::new(1000, 0, 2000, 1000) };
    d.monitors.push(right);
    for (h, at) in [(1, (100, 100)), (2, (100, 100)), (3, (700, 100)), (4, (1500, 500))] {
        d.open(h, "term.exe", "web");
        d.drop_at(h, at, Dropped::ToPin);
    }
    d.swap_with(3, Some(1), (1, at(0, 0)));
    assert_eq!(d.engine.stack((1, at(0, 0))), [3, 2], "1 was brought forward");
    assert_eq!(d.cell(1), Some(at(0, 1)));
    d.monitors.pop();
    d.swap(4, (0, 1));
    let seat = &d.engine.seats()[&1];
    assert_eq!((seat.grid, seat.cell), (1, at(1, 0)), "a free cell, not the one on the missing monitor");
}

#[test]
fn swapping_between_grids_changes_both() {
    // a rule of the first grid doesn't take its window back
    let mut d = Desk::new(&["term"]);
    d.layout.grids.push(Grid::new(2, "Web", "right", (1, 1)));
    d.monitors.push(Monitor { name: "right".into(), area: Rect::new(1000, 0, 2000, 1000) });
    for (h, app, at) in [(1, "term.exe", (100, 100)), (2, "chrome.exe", (1500, 500))] {
        d.open(h, app, "web");
        d.drop_at(h, at, Dropped::ToPin);
    }
    d.swap(2, (0, 0));
    let grids = |d: &Desk| [1, 2].map(|h| d.engine.seats()[&h].grid);
    assert_eq!(grids(&d), [2, 1]);
    d.engine = Engine::default();
    d.step();
    assert_eq!(grids(&d), [2, 1], "after a restart");
}

#[test]
fn stacked_windows_are_held_again_after_a_restart() {
    let mut d = Desk::new(&[]);
    for h in [2, 3, 1] {
        d.open(h, "term.exe", "web");
        d.drop_at(h, (100, 100), Dropped::ToPin);
    }
    d.window(2).info.title = "api".into();
    d.step();
    d.engine = Engine::default();
    d.step();
    assert!((1..=3).all(|h| d.cell(h) == Some(at(0, 0))));
    assert_eq!(d.engine.top((1, at(0, 0))), Some(1));
    d.close(1);
    assert_eq!(d.engine.top((1, at(0, 0))), Some(3));
}

#[test]
fn a_full_grid_does_what_it_was_told() {
    for (when, cell, width) in [
        (WhenFull::AddColumn, Some(at(0, 2)), 333),
        (WhenFull::LeaveAlone, None, 500),
        (WhenFull::Stack, Some(at(1, 1)), 500),
    ] {
        let mut d = Desk::new(&["term"]);
        d.layout.grids[0].when_full = when;
        for h in 1..=5 {
            d.open(h, "term.exe", &format!("w{h}"));
        }
        d.step();
        assert_eq!((d.cell(5), d.window(1).frame.width()), (cell, width), "{when:?}");
        d.close(5);
        assert_eq!(d.window(1).frame.width(), 500, "the extra column goes when it is empty");
    }
}

#[test]
fn a_released_window_stays_out_while_it_is_open() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.step();
    d.engine.release(&mut d.layout, 1);
    d.step();
    assert_eq!((d.cell(1), d.layout.grids[0].places.len()), (None, 0));
    // on another virtual desktop for a while
    let away = std::mem::take(&mut d.open);
    d.engine.forget_closed(|h| h == 1);
    d.step();
    d.open = away;
    d.step();
    assert_eq!(d.cell(1), None);
    d.engine.forget_closed(|_| false);
    d.step();
    assert_eq!(d.cell(1), Some(at(0, 0)), "a new window with the same number");
}

#[test]
fn a_missing_monitor_leaves_its_windows_alone() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.step();
    let monitors = std::mem::take(&mut d.monitors);
    d.window(1).frame = Rect::new(9, 9, 99, 99);
    assert_eq!((d.step(), d.cell(1)), (0, Some(at(0, 0))));
    d.monitors = monitors;
    assert_eq!(d.step(), 1);
}

#[test]
fn a_changed_grid_finds_its_windows_new_cells() {
    let mut d = Desk::new(&["term"]);
    for h in 1..=4 {
        d.open(h, "term.exe", &format!("w{h}"));
    }
    d.step();
    d.close(1);
    d.layout.grids[0].merge(at(0, 0), at(0, 1));
    d.step();
    assert_eq!((d.cell(2), d.window(2).frame), (Some(at(0, 0)), Rect::new(0, 0, 1000, 500)));
    d.layout.grids.clear();
    d.step();
    assert!(d.engine.seats().is_empty());
}

#[test]
fn a_full_grid_that_loses_cells_stacks_their_windows_and_does_not_grow() {
    let full = || {
        let mut d = Desk::new(&["term"]);
        for h in 1..=4 {
            d.open(h, "term.exe", &format!("w{h}"));
        }
        d.step();
        d
    };
    let mut d = full();
    d.layout.grids[0].merge(at(0, 0), at(0, 1));
    d.step();
    assert_eq!((d.cell(1), d.cell(2)), (Some(at(0, 0)), Some(at(0, 0))));
    assert_eq!(d.window(4).frame, Rect::new(500, 500, 1000, 1000));
    let mut d = full();
    d.layout.grids[0].resize(2, 1);
    d.step();
    assert_eq!((d.cell(2), d.cell(4), d.window(1).frame), (Some(at(0, 0)), Some(at(1, 0)), Rect::new(0, 0, 1000, 500)));
    d.engine = Engine::default();
    d.step();
    assert_eq!((d.cell(2), d.cell(4)), (Some(at(0, 0)), Some(at(1, 0))), "also after a restart");
}

#[test]
fn an_added_column_becomes_the_grids_own() {
    let mut d = Desk::new(&["term"]);
    for h in 1..=5 {
        d.open(h, "term.exe", &format!("w{h}"));
    }
    d.step();
    d.layout.grids[0].resize(2, 3);
    d.step();
    d.layout.grids[0].resize(2, 2);
    d.step();
    assert_eq!((d.cell(5), d.window(1).frame.width()), (Some(at(0, 1)), 500));
}

#[test]
fn a_window_moved_into_the_added_column_keeps_it() {
    let mut d = Desk::new(&["term"]);
    for h in 1..=5 {
        d.open(h, "term.exe", &format!("w{h}"));
    }
    d.step();
    d.engine.move_to(&mut d.layout, 1, (1, at(0, 2)));
    d.step();
    assert_eq!((d.cell(1), d.cell(5), d.window(2).frame.width()), (Some(at(0, 2)), Some(at(0, 0)), 334));
}

#[test]
fn a_window_that_refuses_its_size_is_not_pushed_for_ever() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    let asked = (0..20).filter(|_| !d.engine.step(&mut d.layout, &d.monitors, &d.open).is_empty()).count();
    assert_eq!(asked, 6);
    d.layout.grids[0].move_col_line(0, 0.7);
    assert_eq!(d.step(), 1, "a cell that changes is worth another try");
}

#[test]
fn a_window_goes_to_the_cell_chosen_for_it() {
    let mut d = Desk::new(&[]);
    d.open(1, "a.exe", "one");
    d.open(2, "a.exe", "two");
    let windows = d.open.clone();
    d.engine.put(&mut d.layout, &windows[0], (1, at(1, 1)));
    d.engine.put(&mut d.layout, &windows[1], (1, at(0, 0)));
    d.engine.put(&mut d.layout, &windows[0], (1, at(0, 0)));
    d.step();
    assert_eq!((d.cell(1), d.cell(2)), (Some(at(0, 0)), Some(at(0, 0))));
}

#[test]
fn emptying_a_grid_lets_its_windows_go_where_they_are() {
    let mut d = Desk::new(&["term"]);
    d.open(1, "term.exe", "web");
    d.open(2, "term.exe", "api");
    d.step();
    let frame = d.window(1).frame;
    d.engine.empty(&mut d.layout, 1);
    assert_eq!(d.step(), 0);
    assert_eq!((d.cell(1), d.cell(2), d.window(1).frame), (None, None, frame));
    assert!(d.layout.grids[0].places.is_empty());
}

#[test]
fn windows_follow_their_grid_to_another_monitor() {
    let mut d = Desk::new(&[]);
    d.monitors.push(Monitor { name: "tall".into(), area: Rect::new(1000, -500, 1600, 1500) });
    d.open(1, "chrome.exe", "Mail");
    d.drop_at(1, (700, 700), Dropped::ToPin);
    d.layout.move_grid(1, "tall");
    d.step();
    assert_eq!((d.cell(1), d.window(1).frame), (Some(at(1, 1)), Rect::new(1300, 500, 1600, 1500)));
}
