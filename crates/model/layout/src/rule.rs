/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.587769
+ Revised: 	2026/12/23 13:01:54.797926
*/

use serde::{Deserialize, Serialize};

/// What a rule can look at in an open window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    /// The program's file name, such as `alacritty.exe`.
    pub app: String,
    /// The title without a leading status symbol.
    pub title: String,
    /// File names of the programs running inside the window.
    pub running: Vec<String>,
}

/// Lets matching windows join a grid by themselves. Every part that is filled in has to match.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    #[serde(default)]
    pub app: String,
    /// Text the title contains.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub running: String,
}

impl Rule {
    /// An empty rule matches nothing: a half-made rule must never collect every window.
    #[must_use]
    pub fn matches(&self, w: &WindowInfo) -> bool {
        let (app, title, running) = (self.app.trim(), self.title.trim(), self.running.trim());
        if app.is_empty() && title.is_empty() && running.is_empty() {
            return false;
        }
        (app.is_empty() || same_program(app, &w.app))
            && (title.is_empty() || w.title.to_lowercase().contains(&title.to_lowercase()))
            && (running.is_empty() || w.running.iter().any(|r| same_program(running, r)))
    }
}

/// `Alacritty` and `alacritty.exe` are the same program.
#[must_use]
pub fn same_program(a: &str, b: &str) -> bool {
    let plain = |s: &str| {
        let s = s.to_lowercase();
        s.strip_suffix(".exe").map(str::to_owned).unwrap_or(s)
    };
    plain(a) == plain(b)
}
