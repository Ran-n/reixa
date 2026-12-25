/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/25 16:57:40.865825
+ Revised: 	2026/12/25 16:57:40.865825
*/

//! The layouts before each change, for Undo. It takes back what the user changed in the layouts, not which windows were
//! put in a grid or taken out of it since: those stay as they are.

use std::collections::BTreeSet;

use reixa_layout::{Cell, Document, Grid, Layout};
use reixa_placement::Engine;

const STEPS: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undo {
    Undoable,
    /// One of a run, such as a line being dragged: the whole run is undone at once.
    Run,
    Not,
}

struct Step {
    layouts: Vec<Layout>,
    active: usize,
}

#[derive(Default)]
pub struct History {
    steps: Vec<Step>,
    in_run: bool,
}

impl History {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The layouts were changed; `layouts` and `active` are those from before.
    pub fn note(&mut self, undo: Undo, layouts: Vec<Layout>, active: usize) {
        let goes_on = undo == Undo::Run && self.in_run;
        self.in_run = undo == Undo::Run;
        if undo == Undo::Not || goes_on {
            return;
        }
        self.steps.push(Step { layouts, active });
        let extra = self.steps.len().saturating_sub(STEPS);
        self.steps.drain(..extra);
    }

    /// What comes next is a run of its own.
    pub const fn end_run(&mut self) {
        self.in_run = false;
    }

    /// The user took these windows out of the layout in force: no step brings them back.
    pub fn let_go(&mut self, document: &Document, windows: &BTreeSet<isize>) {
        if windows.is_empty() {
            return;
        }
        let (mut at, mut after) = (document.active, document.layouts.len());
        for step in self.steps.iter_mut().rev() {
            if step.layouts.len() > after && at >= step.active {
                at += 1;
            }
            after = step.layouts.len();
            // the layout was added later than this
            let Some(layout) = step.layouts.get_mut(at) else { return };
            layout.grids.iter_mut().for_each(|g| g.places.retain(|p| !windows.contains(&p.window)));
        }
    }

    /// Goes back one step, with the windows the grids hold now.
    pub fn take_back(&mut self, document: &mut Document, engine: &mut Engine) {
        self.in_run = false;
        let Some(step) = self.steps.pop() else { return };
        let now = std::mem::replace(&mut document.layouts, step.layouts);
        let removed = (now.len() < document.layouts.len()).then_some(step.active);
        for (i, layout) in document.layouts.iter_mut().enumerate() {
            let Some(at) = place_now(i, removed) else { continue };
            if let Some(current) = now.get(at) {
                keep_windows(layout, current);
            }
        }
        let before = document.active;
        if now.len() != document.layouts.len() {
            document.active = step.active;
        }
        if place_now(document.active, removed) == Some(before) {
            engine.reseat();
        } else {
            engine.clear();
        }
    }
}

/// Where the layout that was number `i` is now; `None` for the one that was removed.
fn place_now(i: usize, removed: Option<usize>) -> Option<usize> {
    match removed {
        Some(gone) if i == gone => None,
        Some(gone) if i > gone => Some(i - 1),
        _ => Some(i),
    }
}

/// Gives the grids of an earlier `layout` the windows they have in the `current` one. In a grid whose cells are others
/// now, a window that was there then goes back to its cell of then.
fn keep_windows(layout: &mut Layout, current: &Layout) {
    for grid in &mut layout.grids {
        if let Some(now) = current.grid(grid.id).filter(|now| same_cells(grid, now)) {
            grid.places.clone_from(&now.places);
            continue;
        }
        let elsewhere = |window| current.grids.iter().any(|g| g.id != grid.id && holds(g, window));
        grid.places.retain(|p| !elsewhere(p.window));
        let Some(now) = current.grid(grid.id) else { continue };
        for place in &now.places {
            if !holds(grid, place.window) {
                let mut place = place.clone();
                place.cell = nearest(grid, place.cell);
                grid.places.push(place);
            }
        }
    }
}

fn holds(grid: &Grid, window: isize) -> bool {
    grid.places.iter().any(|p| p.window == window)
}

fn same_cells(a: &Grid, b: &Grid) -> bool {
    (a.rows.len(), a.cols.len(), &a.merged) == (b.rows.len(), b.cols.len(), &b.merged)
}

/// The cell of `grid` that stands for one it may not have.
fn nearest(grid: &Grid, cell: Cell) -> Cell {
    grid.owner(Cell { row: cell.row.min(grid.rows.len() - 1), col: cell.col.min(grid.cols.len() - 1) })
}

#[cfg(test)]
mod tests;
