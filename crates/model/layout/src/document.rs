/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:22.600153
+ Revised: 	2026/12/23 17:29:40.469684
*/

use serde::{Deserialize, Serialize};

use crate::Layout;

/// Everything that is saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    pub layouts: Vec<Layout>,
    /// The layout in force.
    pub active: usize,
    pub settings: Settings,
}

impl Document {
    /// The layout in force. A saved number that is out of range means the last one.
    #[must_use]
    pub fn layout(&self) -> Option<&Layout> {
        self.layouts.get(self.active).or(self.layouts.last())
    }

    pub fn layout_mut(&mut self) -> Option<&mut Layout> {
        let i = self.active.min(self.layouts.len().checked_sub(1)?);
        self.layouts.get_mut(i)
    }

    /// Removes a layout and keeps the one in force, unless that is the one removed.
    pub fn remove_layout(&mut self, i: usize) {
        if i < self.layouts.len() && self.layouts.len() > 1 {
            self.layouts.remove(i);
            if i < self.active || self.active >= self.layouts.len() {
                self.active -= 1;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// A language code; empty follows Windows.
    pub language: String,
    /// Held while a window is dragged, it lights up the cells and lets the window join.
    pub drag_key: DragKey,
    pub start_with_windows: bool,
    pub panels: Panels,
    pub shortcuts: Shortcuts,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            language: String::new(),
            drag_key: DragKey::default(),
            start_with_windows: true,
            panels: Panels::default(),
            shortcuts: Shortcuts::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DragKey {
    #[default]
    Shift,
    Ctrl,
    Alt,
    /// No key: every window dropped on a grid joins it.
    None,
}

/// Which side panels of the window are open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panels {
    pub left: bool,
    pub right: bool,
    /// The rarely needed options of a grid.
    pub more: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Self { left: true, right: true, more: false }
    }
}

/// Global shortcuts, such as `Ctrl+Alt+P`; empty is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    pub pause: String,
    pub next_layout: String,
    pub next_cell: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self { pause: "Ctrl+Alt+P".into(), next_layout: "Ctrl+Alt+L".into(), next_cell: "Ctrl+Alt+N".into() }
    }
}
