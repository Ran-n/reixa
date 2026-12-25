/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.543117
+ Revised: 	2026/12/25 16:57:41.428734
*/

//! What the user sets up: layouts, the grids in them, their cells and their rules.

mod document;
mod geometry;
mod grid;
mod rule;

pub use document::{Document, DragKey, Panels, Settings, Shortcuts, Theme};
pub use geometry::{Point, Rect};
pub use grid::{Cell, Columns, Grid, Place, Span, WhenFull};
pub use rule::{Rule, WindowInfo, same_program};

use serde::{Deserialize, Serialize};

/// A named set of grids. Only monitors that a grid names are ever touched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    #[serde(default)]
    pub grids: Vec<Grid>,
    /// Monitors the layout leaves alone: they are not in the picture, and a grid on one holds nothing.
    #[serde(default)]
    pub hidden_monitors: Vec<String>,
}

impl Layout {
    /// An id no grid in this layout uses.
    #[must_use]
    pub fn next_grid_id(&self) -> u32 {
        self.grids.iter().map(|g| g.id).max().map_or(1, |id| id + 1)
    }

    #[must_use]
    pub fn grid(&self, id: u32) -> Option<&Grid> {
        self.grids.iter().find(|g| g.id == id)
    }

    /// Moves a grid to another monitor, with everything in it. A grid already there takes its old monitor.
    pub fn move_grid(&mut self, id: u32, monitor: &str) {
        let Some(old) = self.grid(id).map(|g| g.monitor.clone()) else { return };
        for g in &mut self.grids {
            if g.id == id {
                monitor.clone_into(&mut g.monitor);
            } else if g.monitor == monitor {
                g.monitor.clone_from(&old);
            }
        }
        self.hidden_monitors.retain(|m| m != monitor);
    }

    pub fn grid_mut(&mut self, id: u32) -> Option<&mut Grid> {
        self.grids.iter_mut().find(|g| g.id == id)
    }
}
