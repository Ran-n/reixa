/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.736547
+ Revised: 	2026/12/23 17:29:42.984841
*/

//! Decides which window sits in which cell and what has to move. It never talks to the system: it is given
//! what is open and answers with the moves to make.

mod engine;
mod seats;

pub use engine::Engine;
pub use seats::{Seat, SeatedBy};

use reixa_layout::{Rect, WindowInfo};

/// The system's name for a window.
pub type Handle = isize;

/// An open window, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub handle: Handle,
    pub info: WindowInfo,
    /// Its visible edges.
    pub frame: Rect,
    pub state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Normal,
    /// Minimised, maximised or being dragged: it keeps its cell but isn't moved.
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub name: String,
    /// The part the taskbar leaves free.
    pub area: Rect,
}

/// Put this window's visible edges here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub handle: Handle,
    pub to: Rect,
}

/// How the user let go of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// Just moved it: it joins nothing, and leaves its grid when it is dropped outside its cell.
    Plain,
    /// Asked for it to join the cell under the pointer.
    ToPin,
}
