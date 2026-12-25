/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.703120
+ Revised: 	2026/12/25 16:57:41.492666
*/

use std::collections::{BTreeMap, BTreeSet};

use reixa_layout::{Cell, Columns, Grid, Layout, Point, Rect};

use crate::seats::Seats;
use crate::{Dropped, Handle, Monitor, Move, Open, Seat, SeatedBy, State};

/// Edges this close to the cell's count as in place.
const TOLERANCE: i32 = 2;
/// A window that refuses its size this many times is left alone until it changes.
const MAX_TRIES: u8 = 5;

/// Keeps every window in its cell.
#[derive(Debug, Default)]
pub struct Engine {
    seats: Seats,
    /// Taken out by the user: rules don't collect them again while they are open ([`Engine::forget_closed`]).
    released: BTreeSet<Handle>,
}

impl Engine {
    /// Forgets who sits where, for a change of layout.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Seats every window again from the places noted in the grids. Those taken out stay out.
    pub fn reseat(&mut self) {
        self.seats = Seats::default();
    }

    /// The windows the user took out of this layout.
    #[must_use]
    pub const fn released(&self) -> &BTreeSet<Handle> {
        &self.released
    }

    /// Forgets the windows taken out that no longer exist. One that is only out of sight, such as on another virtual
    /// desktop, isn't in the list `step` gets, but is still open.
    pub fn forget_closed(&mut self, exists: impl Fn(Handle) -> bool) {
        self.released.retain(|h| exists(*h));
    }

    #[must_use]
    pub fn seats(&self) -> &BTreeMap<Handle, Seat> {
        &self.seats.0
    }

    /// Brings the seats up to date with what is open and says what has to move.
    pub fn step(&mut self, layout: &mut Layout, monitors: &[Monitor], open: &[Open]) -> Vec<Move> {
        self.seats.0.retain(|h, _| open.iter().any(|w| w.handle == *h));
        self.follow_grid_changes(layout);
        self.follow_titles(layout, open);
        self.seat_new(layout, monitors, open);
        self.moves(layout, monitors, open)
    }

    /// The user let go of a window at `at`. Only one dropped to be pinned gets the cell there. A seated window
    /// that is just dragged out of its cell leaves the grid.
    pub fn dropped(&mut self, layout: &mut Layout, monitors: &[Monitor], (w, at, how): (&Open, Point, Dropped)) {
        let target = self.cell_at(layout, monitors, at);
        let own = self.seats.0.get(&w.handle).map(|s| (s.grid, s.cell));
        match target {
            Some(target) if how == Dropped::ToPin => self.put(layout, w, target),
            _ if target != own => self.release(layout, w.handle),
            _ => {}
        }
    }

    /// Gives a window the cell the user chose for it, on top of whoever is there. The others stay.
    pub fn put(&mut self, layout: &mut Layout, w: &Open, (grid, cell): (u32, Cell)) {
        self.released.remove(&w.handle);
        let old = self.seats.0.remove(&w.handle);
        if let Some(g) = old.and_then(|s| layout.grid_mut(s.grid)) {
            g.forget(w.handle);
        }
        self.seat(layout, w, (grid, cell, SeatedBy::Hand));
    }

    /// Gives a window the cell the user chose for it; `other`, a window there, takes its old cell. When it had none, or
    /// one on a missing monitor, `other` goes to a free cell of the grid, and without any it stays, underneath. The
    /// grid never grows for it.
    pub fn swap(
        &mut self,
        layout: &mut Layout,
        monitors: &[Monitor],
        (w, other, target): (&Open, Option<Handle>, (u32, Cell)),
    ) {
        let own = self.seats.0.get(&w.handle).map(|s| ((s.grid, s.cell), s.extra));
        let own = own.filter(|(c, _)| layout.grid(c.0).is_some_and(|g| area_of(g, monitors).is_some()));
        let other = other.filter(|o| *o != w.handle);
        self.put(layout, w, target);
        if own.is_some_and(|(cell, _)| cell == target) {
            return;
        }
        let free = || layout.grid(target.0).and_then(|g| self.seats.free_cell(g)).map(|c| ((target.0, c), false));
        if let (Some(other), Some(room)) = (other, own.or_else(free)) {
            self.relocate(layout, other, room);
        }
    }

    /// The windows in a cell, the top one first.
    #[must_use]
    pub fn stack(&self, (grid, cell): (u32, Cell)) -> Vec<Handle> {
        let mut here = self.seats.stacked(grid, cell);
        here.sort_by_key(|h| std::cmp::Reverse(self.seats.0.get(h).map(|s| s.turn)));
        here
    }

    /// The window on top in a cell.
    #[must_use]
    pub fn top(&self, (grid, cell): (u32, Cell)) -> Option<Handle> {
        self.seats.at(grid, cell)
    }

    /// Takes every window out of a grid; they stay where they are on the screen.
    pub fn empty(&mut self, layout: &mut Layout, grid: u32) {
        let inside: Vec<Handle> = self.seats.0.iter().filter(|(_, s)| s.grid == grid).map(|(h, _)| *h).collect();
        for handle in inside {
            self.release(layout, handle);
        }
        if let Some(g) = layout.grid_mut(grid) {
            g.places.clear();
        }
    }

    /// Moves a seated window to a cell; the one on top there takes its old one.
    pub fn move_to(&mut self, layout: &mut Layout, handle: Handle, target: (u32, Cell)) {
        let other = self.top(target).filter(|o| *o != handle);
        let Some(old) = self.seats.0.get(&handle).map(|s| ((s.grid, s.cell), s.extra)) else { return };
        let added = is_added(layout, target);
        self.relocate(layout, handle, (target, added));
        if let Some(other) = other {
            self.relocate(layout, other, old);
        }
    }

    /// Gives a seated window another cell, on top of whoever is there, and says whether that one is an added one.
    fn relocate(&mut self, layout: &mut Layout, handle: Handle, ((grid, cell), extra): ((u32, Cell), bool)) {
        let turn = self.seats.next_turn();
        let Some(seat) = self.seats.0.get_mut(&handle) else { return };
        let old = std::mem::replace(&mut seat.grid, grid);
        (seat.cell, seat.extra, seat.turn, seat.tries) = (cell, extra, turn, 0);
        if let Some(g) = layout.grid_mut(old) {
            g.forget(handle);
        }
        self.note(layout, handle);
    }

    /// Takes a window out of its grid and forgets its place.
    pub fn release(&mut self, layout: &mut Layout, handle: Handle) {
        let Some(seat) = self.seats.0.remove(&handle) else { return };
        self.released.insert(handle);
        if let Some(g) = layout.grid_mut(seat.grid) {
            g.forget(handle);
        }
    }

    /// The grid and cell under a point.
    #[must_use]
    pub fn cell_at(&self, layout: &Layout, monitors: &[Monitor], at: Point) -> Option<(u32, Cell)> {
        layout.grids.iter().find_map(|g| {
            let cells = self.cells_of(g, area_of(g, monitors)?);
            cells.into_iter().find(|(_, r)| r.contains(at)).map(|(c, _)| (g.id, c))
        })
    }

    /// Every cell of a grid as it is now, and where it is on `area`.
    #[must_use]
    pub fn cells_of(&self, grid: &Grid, area: Rect) -> Vec<(Cell, Rect)> {
        let columns = self.seats.columns(grid);
        let mut cells = grid.cells();
        if columns == Columns::WithExtra {
            cells.extend(grid.extra_cells());
        }
        cells.into_iter().map(|c| (c, grid.rect(c, area, columns))).collect()
    }

    fn follow_grid_changes(&mut self, layout: &mut Layout) {
        let handles: Vec<Handle> = self.seats.0.keys().copied().collect();
        for h in handles {
            let Some(next) = self.seats.0.get(&h).map(|s| self.cell_after_change(layout, s)) else { continue };
            match (next, self.seats.0.get_mut(&h)) {
                (Some((cell, extra)), Some(seat)) if cell != seat.cell => {
                    (seat.cell, seat.extra, seat.tries) = (cell, extra, 0);
                    self.note(layout, h);
                }
                (Some((_, extra)), Some(seat)) => seat.extra = extra,
                (None, _) => drop(self.seats.0.remove(&h)),
                (_, None) => {}
            }
        }
    }

    /// The seat's own cell while it exists, else another, and whether it is in the added column. `None` without
    /// the grid.
    fn cell_after_change(&self, layout: &Layout, seat: &Seat) -> Option<(Cell, bool)> {
        let grid = layout.grid(seat.grid)?;
        let own = grid.cells().contains(&seat.cell);
        let added = !own && seat.extra && Seats::exists(grid, seat.cell);
        if own || added { Some((seat.cell, added)) } else { Some((self.seats.after_change(grid, seat), false)) }
    }

    /// A renamed window keeps its cell, unless a rule brought it and its new name is that of a free cell's last window:
    /// it goes there, because programs show their final name only some time after they open.
    fn follow_titles(&mut self, layout: &mut Layout, open: &[Open]) {
        for w in open.iter().filter(|w| !w.info.title.is_empty()) {
            let Some(seat) = self.seats.0.get(&w.handle).filter(|s| s.title != w.info.title) else { continue };
            let grid = layout.grid(seat.grid).filter(|_| seat.by == SeatedBy::Rule);
            let old = grid.and_then(|g| self.seats.old_cell(g, &w.info.app, &w.info.title));
            let cell = old.unwrap_or(seat.cell);
            let Some(seat) = self.seats.0.get_mut(&w.handle) else { continue };
            seat.title.clone_from(&w.info.title);
            (seat.cell, seat.tries) = (cell, 0);
            seat.extra &= old.is_none();
            self.note(layout, w.handle);
        }
    }

    fn seat_new(&mut self, layout: &mut Layout, monitors: &[Monitor], open: &[Open]) {
        let ids: Vec<u32> = layout.grids.iter().map(|g| g.id).collect();
        for id in ids {
            for (w, by) in self.joining(layout, monitors, (id, open)) {
                self.seat_in_free_cell(layout, w, (id, by));
            }
        }
    }

    fn seat_in_free_cell(&mut self, layout: &mut Layout, w: &Open, (id, by): (u32, SeatedBy)) {
        let Some(grid) = layout.grid(id) else { return };
        let own = self.seats.own_cell(grid, w.handle, &w.info.app);
        let cell = match by {
            SeatedBy::Hand => own,
            SeatedBy::Rule => own.or_else(|| self.seats.pick(grid, &w.info.app, &w.info.title)),
        };
        if let Some(cell) = cell {
            self.seat(layout, w, (id, cell, by));
        }
    }

    /// The windows joining a grid: those that were in it, in the order they were stacked, then returning ones,
    /// then in the order they are on the screen.
    fn joining<'a>(
        &self,
        layout: &Layout,
        monitors: &[Monitor],
        (id, open): (u32, &'a [Open]),
    ) -> Vec<(&'a Open, SeatedBy)> {
        let Some(grid) = layout.grid(id) else { return Vec::new() };
        let Some(area) = area_of(grid, monitors) else { return Vec::new() };
        let mut new: Vec<_> = open.iter().filter_map(|w| Some((w, self.joins(layout, grid, w)?))).collect();
        new.sort_by_key(|(w, _)| {
            let returning = self.seats.old_cell(grid, &w.info.app, &w.info.title).is_some();
            let stacked = grid.places.iter().position(|p| p.window == w.handle).unwrap_or(usize::MAX);
            (stacked, !returning, row_of(grid, area, w.frame), w.frame.left, w.handle)
        });
        new
    }

    /// Why a window joins a grid by itself: a rule, or it was in it when Reixa stopped.
    fn joins(&self, layout: &Layout, grid: &Grid, w: &Open) -> Option<SeatedBy> {
        if self.seats.0.contains_key(&w.handle) || self.released.contains(&w.handle) {
            return None;
        }
        // a rule doesn't take it from the grid the user put it in
        let mut others = layout.grids.iter().filter(|g| g.id != grid.id);
        if others.any(|g| self.seats.own_cell(g, w.handle, &w.info.app).is_some()) {
            return None;
        }
        if grid.rules.iter().any(|r| r.matches(&w.info)) {
            return Some(SeatedBy::Rule);
        }
        self.seats.own_cell(grid, w.handle, &w.info.app).map(|_| SeatedBy::Hand)
    }

    fn seat(&mut self, layout: &mut Layout, w: &Open, (grid, cell, by): (u32, Cell, SeatedBy)) {
        let (app, title) = (w.info.app.clone(), w.info.title.clone());
        let turn = self.seats.next_turn();
        let extra = is_added(layout, (grid, cell));
        self.seats.0.insert(
            w.handle,
            Seat { grid, cell, by, app, title, turn, extra, last: Rect::default(), sent: Rect::default(), tries: 0 },
        );
        self.note(layout, w.handle);
    }

    fn note(&self, layout: &mut Layout, handle: Handle) {
        let Some(seat) = self.seats.0.get(&handle) else { return };
        let Some(grid) = layout.grid_mut(seat.grid) else { return };
        seat.note_in(grid, handle, &self.seats.stacked(seat.grid, seat.cell));
    }

    fn moves(&mut self, layout: &Layout, monitors: &[Monitor], open: &[Open]) -> Vec<Move> {
        let mut moves = Vec::new();
        for w in open.iter().filter(|w| w.state == State::Normal) {
            let Some(grid) = self.seats.0.get(&w.handle).and_then(|s| layout.grid(s.grid)) else { continue };
            let Some(area) = area_of(grid, monitors) else { continue };
            let columns = self.seats.columns(grid);
            let Some(seat) = self.seats.0.get_mut(&w.handle) else { continue };
            let to = grid.rect(seat.cell, area, columns);
            if seat.should_move(w.frame, to) {
                moves.push(Move { handle: w.handle, to });
            }
        }
        moves
    }
}

impl Seat {
    fn should_move(&mut self, frame: Rect, to: Rect) -> bool {
        if frame.is_close_to(&to, TOLERANCE) {
            self.tries = 0;
            return false;
        }
        let again = frame == self.last && to == self.sent;
        self.tries = if again { self.tries.saturating_add(1) } else { 0 };
        (self.last, self.sent) = (frame, to);
        self.tries <= MAX_TRIES
    }
}

/// Whether a cell is in the column a full grid adds.
fn is_added(layout: &Layout, (grid, cell): (u32, Cell)) -> bool {
    layout.grid(grid).is_some_and(|g| cell.col >= g.cols.len())
}

fn area_of(grid: &Grid, monitors: &[Monitor]) -> Option<Rect> {
    monitors.iter().find(|m| m.name == grid.monitor).map(|m| m.area)
}

const fn middle(r: Rect) -> Point {
    Point { x: r.left + r.width() / 2, y: r.top + r.height() / 2 }
}

/// The row a window is nearest to, so a first fill keeps the order windows already had.
fn row_of(grid: &Grid, area: Rect, frame: Rect) -> i32 {
    ((middle(frame).y - area.top) * grid.rows.len() as i32).div_euclid(area.height().max(1))
}
