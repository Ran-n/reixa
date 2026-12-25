/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.495555
+ Revised: 	2026/12/25 16:57:41.394103
*/

use serde::{Deserialize, Serialize};

use crate::{Rect, Rule};

/// The smallest share of the monitor a row or column can be dragged to.
const MIN_SHARE: f32 = 0.05;
/// More rows or columns than this leave cells too small to use.
const MAX_TRACKS: usize = 12;

/// A cell, named by its row and column; a merged cell by its top left one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
}

/// Cells merged into one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub at: Cell,
    pub rows: usize,
    pub cols: usize,
}

impl Span {
    /// The smallest span holding both cells.
    #[must_use]
    pub fn between(a: Cell, b: Cell) -> Self {
        let at = Cell { row: a.row.min(b.row), col: a.col.min(b.col) };
        Self { at, rows: a.row.max(b.row) - at.row + 1, cols: a.col.max(b.col) - at.col + 1 }
    }

    #[must_use]
    pub const fn contains(&self, c: Cell) -> bool {
        c.row >= self.at.row
            && c.row < self.at.row + self.rows
            && c.col >= self.at.col
            && c.col < self.at.col + self.cols
    }

    const fn overlaps(&self, o: &Self) -> bool {
        self.at.row < o.at.row + o.rows
            && o.at.row < self.at.row + self.rows
            && self.at.col < o.at.col + o.cols
            && o.at.col < self.at.col + self.cols
    }

    fn joined(&self, o: &Self) -> Self {
        let end = |s: &Self| Cell { row: s.at.row + s.rows - 1, col: s.at.col + s.cols - 1 };
        let (a, b) = (end(self), end(o));
        let at = Cell { row: self.at.row.min(o.at.row), col: self.at.col.min(o.at.col) };
        Self::between(at, Cell { row: a.row.max(b.row), col: a.col.max(b.col) })
    }
}

/// What happens to a window that joins when every cell is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhenFull {
    /// One more column, for as long as it is needed.
    #[default]
    AddColumn,
    LeaveAlone,
    /// On top of the window in the last cell.
    Stack,
}

/// Whether the column that a full grid adds is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Columns {
    Normal,
    WithExtra,
}

/// The window last seen in a cell. The same window is held again after Reixa restarts; another one with the same
/// program and title only when a rule brings it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub cell: Cell,
    pub app: String,
    pub title: String,
    /// The system's name for the window, for as long as it is open.
    #[serde(default)]
    pub window: isize,
}

/// A grid on one monitor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    pub id: u32,
    pub name: String,
    pub monitor: String,
    /// Share of the height of each row; they add up to 1.
    pub rows: Vec<f32>,
    /// Share of the width of each column; they add up to 1.
    pub cols: Vec<f32>,
    #[serde(default)]
    pub merged: Vec<Span>,
    /// None: only windows the user drops here join.
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub when_full: WhenFull,
    #[serde(default)]
    pub places: Vec<Place>,
}

impl Grid {
    #[must_use]
    pub fn new(id: u32, name: &str, monitor: &str, (rows, cols): (usize, usize)) -> Self {
        Self {
            id,
            name: name.to_owned(),
            monitor: monitor.to_owned(),
            rows: even(rows),
            cols: even(cols),
            merged: Vec::new(),
            rules: Vec::new(),
            when_full: WhenFull::default(),
            places: Vec::new(),
        }
    }

    /// Changes the number of rows and columns. The sizes of a side that keeps its number stay.
    pub fn resize(&mut self, rows: usize, cols: usize) {
        if rows.clamp(1, MAX_TRACKS) != self.rows.len() {
            self.rows = even(rows);
        }
        if cols.clamp(1, MAX_TRACKS) != self.cols.len() {
            self.cols = even(cols);
        }
        let (r, c) = (self.rows.len(), self.cols.len());
        self.merged.retain(|m| m.at.row + m.rows <= r && m.at.col + m.cols <= c);
        self.places.retain(|p| p.cell.row < r && p.cell.col < c);
    }

    /// Every cell, row by row, without the extra column.
    #[must_use]
    pub fn cells(&self) -> Vec<Cell> {
        let all = (0..self.rows.len()).flat_map(|row| (0..self.cols.len()).map(move |col| Cell { row, col }));
        all.filter(|c| self.owner(*c) == *c).collect()
    }

    /// The cells of the column that is added when the grid is full.
    #[must_use]
    pub fn extra_cells(&self) -> Vec<Cell> {
        (0..self.rows.len()).map(|row| Cell { row, col: self.cols.len() }).collect()
    }

    /// The cell that stands for `c`: itself, or the merged cell it is part of.
    #[must_use]
    pub fn owner(&self, c: Cell) -> Cell {
        self.merged.iter().find(|m| m.contains(c)).map_or(c, |m| m.at)
    }

    /// Whether the grid has all of `span` itself; the column a full grid adds comes and goes, so it can't be merged.
    #[must_use]
    pub fn holds(&self, span: &Span) -> bool {
        span.at.row + span.rows <= self.rows.len() && span.at.col + span.cols <= self.cols.len()
    }

    /// Merges everything between two of its cells, taking in any merged cell it touches.
    pub fn merge(&mut self, a: Cell, b: Cell) {
        let mut span = Span::between(a, b);
        if !self.holds(&span) {
            return;
        }
        while let Some(i) = self.merged.iter().position(|m| m.overlaps(&span)) {
            span = span.joined(&self.merged.remove(i));
        }
        if span.rows * span.cols > 1 {
            self.merged.push(span);
        }
    }

    /// Splits the merged cell that holds `c`.
    pub fn split(&mut self, c: Cell) {
        self.merged.retain(|m| !m.contains(c));
    }

    /// Moves the line after column `line` to `share` of the width; its neighbours take up the change.
    pub fn move_col_line(&mut self, line: usize, share: f32) {
        move_line(&mut self.cols, line, share);
    }

    /// Moves the line after row `line` to `share` of the height; its neighbours take up the change.
    pub fn move_row_line(&mut self, line: usize, share: f32) {
        move_line(&mut self.rows, line, share);
    }

    /// Where a cell is on a monitor whose usable area is `area`.
    #[must_use]
    pub fn rect(&self, cell: Cell, area: Rect, columns: Columns) -> Rect {
        let span = self.merged.iter().find(|m| m.at == cell);
        let (rows, cols) = span.map_or((1, 1), |m| (m.rows, m.cols));
        let shrink =
            if columns == Columns::WithExtra { self.cols.len() as f32 / (self.cols.len() + 1) as f32 } else { 1.0 };
        let x = |i: usize| match i <= self.cols.len() {
            true => edge(&self.cols, i) * shrink,
            false => 1.0,
        };
        let px = |from: i32, size: i32, share: f32| from + (size as f32 * share).round() as i32;
        Rect::new(
            px(area.left, area.width(), x(cell.col)),
            px(area.top, area.height(), edge(&self.rows, cell.row)),
            px(area.left, area.width(), x(cell.col + cols)),
            px(area.top, area.height(), edge(&self.rows, cell.row + rows)),
        )
    }

    /// Notes which window is in a cell. A window has one place. A cell remembers the windows stacked in it now
    /// (`stacked`), the last one on top, and no others.
    pub fn remember(&mut self, place: Place, stacked: &[isize]) {
        self.places.retain(|p| p.cell != place.cell || p.window == place.window || stacked.contains(&p.window));
        match self.places.iter_mut().find(|p| p.window == place.window && p.cell == place.cell) {
            Some(known) => *known = place,
            None => {
                self.forget(place.window);
                self.places.push(place);
            }
        }
    }

    /// Forgets the place of a window.
    pub fn forget(&mut self, window: isize) {
        self.places.retain(|p| p.window != window);
    }
}

fn even(n: usize) -> Vec<f32> {
    let n = n.clamp(1, MAX_TRACKS);
    vec![1.0 / n as f32; n]
}

/// Where track `i` starts; the end of the last one is exactly 1, whatever the rounding.
fn edge(tracks: &[f32], i: usize) -> f32 {
    if i >= tracks.len() { 1.0 } else { tracks[..i].iter().sum() }
}

fn move_line(tracks: &mut [f32], line: usize, share: f32) {
    if line + 1 >= tracks.len() {
        return;
    }
    let start = edge(tracks, line);
    let both = tracks[line] + tracks[line + 1];
    let min = MIN_SHARE.min(both / 2.0);
    let first = (share - start).clamp(min, both - min);
    tracks[line] = first;
    tracks[line + 1] = both - first;
}
