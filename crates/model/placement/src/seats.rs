/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.769509
+ Revised: 	2026/12/25 16:57:41.522678
*/

use std::collections::BTreeMap;

use reixa_layout::{Cell, Columns, Grid, Place, Rect, WhenFull};

use crate::Handle;

/// Who put a window in its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatedBy {
    Rule,
    Hand,
}

/// A window's cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub grid: u32,
    pub cell: Cell,
    pub by: SeatedBy,
    pub app: String,
    pub title: String,
    /// Of the windows stacked in a cell, the one with the highest is on top.
    pub turn: u64,
    /// In the column a full grid added, not in one of its own.
    pub(crate) extra: bool,
    pub(crate) last: Rect,
    /// Where it was last told to go; a cell that changes is worth new tries.
    pub(crate) sent: Rect,
    pub(crate) tries: u8,
}

/// Every seated window.
#[derive(Debug, Default)]
pub(crate) struct Seats(pub BTreeMap<Handle, Seat>);

impl Seats {
    /// The window on top in a cell.
    pub fn at(&self, grid: u32, cell: Cell) -> Option<Handle> {
        let here = self.0.iter().filter(|(_, s)| s.grid == grid && s.cell == cell);
        here.max_by_key(|(_, s)| s.turn).map(|(h, _)| *h)
    }

    /// Every window in a cell.
    pub fn stacked(&self, grid: u32, cell: Cell) -> Vec<Handle> {
        self.0.iter().filter(|(_, s)| s.grid == grid && s.cell == cell).map(|(h, _)| *h).collect()
    }

    /// The turn that puts a window on top of all others.
    pub fn next_turn(&self) -> u64 {
        self.0.values().map(|s| s.turn).max().map_or(0, |t| t + 1)
    }

    pub fn is_free(&self, grid: u32, cell: Cell) -> bool {
        self.at(grid, cell).is_none()
    }

    pub fn free_cell(&self, grid: &Grid) -> Option<Cell> {
        grid.cells().into_iter().find(|c| self.is_free(grid.id, *c))
    }

    pub fn columns(&self, grid: &Grid) -> Columns {
        let extra = self.0.values().any(|s| s.grid == grid.id && s.cell.col >= grid.cols.len());
        if extra { Columns::WithExtra } else { Columns::Normal }
    }

    /// The cell a new window gets: its old one, else a free one nobody is expected back in, else any free
    /// one, else what the grid does when it is full.
    pub fn pick(&self, grid: &Grid, app: &str, title: &str) -> Option<Cell> {
        if let Some(cell) = self.old_cell(grid, app, title) {
            return Some(cell);
        }
        let free: Vec<Cell> = grid.cells().into_iter().filter(|c| self.is_free(grid.id, *c)).collect();
        let unclaimed = free.iter().find(|c| !grid.places.iter().any(|p| p.cell == **c));
        unclaimed.or(free.first()).copied().or_else(|| self.overflow(grid))
    }

    fn overflow(&self, grid: &Grid) -> Option<Cell> {
        match grid.when_full {
            WhenFull::AddColumn => grid.extra_cells().into_iter().find(|c| self.is_free(grid.id, *c)),
            WhenFull::LeaveAlone => None,
            WhenFull::Stack => grid.cells().last().copied(),
        }
    }

    /// The free cell this window was last seen in.
    pub fn old_cell(&self, grid: &Grid, app: &str, title: &str) -> Option<Cell> {
        let places = grid.places.iter().filter(|p| !title.is_empty() && p.app == app && p.title == title);
        places.map(|p| p.cell).find(|c| grid.cells().contains(c) && self.is_free(grid.id, *c))
    }

    /// The cell this very window was in before Reixa restarted, also when it shared it.
    pub fn own_cell(&self, grid: &Grid, handle: Handle, app: &str) -> Option<Cell> {
        let place = grid.places.iter().find(|p| p.window == handle && p.app == app)?;
        Self::exists(grid, place.cell).then_some(place.cell)
    }

    /// The cell for a window whose own went when the grid was changed: the merged one that took it in, else a free
    /// one, else the nearest, on top of who is there. The grid doesn't grow for it.
    pub fn after_change(&self, grid: &Grid, seat: &Seat) -> Cell {
        let merged = grid.owner(seat.cell);
        if grid.cells().contains(&merged) {
            return merged;
        }
        self.free_cell(grid).unwrap_or_else(|| {
            let (row, col) = (seat.cell.row.min(grid.rows.len() - 1), seat.cell.col.min(grid.cols.len() - 1));
            grid.owner(Cell { row, col })
        })
    }

    /// Whether a cell exists, counting the column a full grid may add.
    pub fn exists(grid: &Grid, cell: Cell) -> bool {
        grid.cells().contains(&cell) || (grid.when_full == WhenFull::AddColumn && grid.extra_cells().contains(&cell))
    }
}

impl Seat {
    /// Notes in the grid who sits here.
    pub(crate) fn note_in(&self, grid: &mut Grid, window: Handle, stacked: &[Handle]) {
        let place = Place { cell: self.cell, app: self.app.clone(), title: self.title.clone(), window };
        if !grid.places.contains(&place) {
            grid.remember(place, stacked);
        }
    }
}
