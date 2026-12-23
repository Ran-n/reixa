/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.384219
+ Revised: 	2026/12/23 21:48:19.563869
*/

//! Reixa's in-app updater, window side: the banner, Settings › Updates, the schedule of automatic
//! checks, and the threads that check and download. The rules are in the UI-free `reixa-update`
//! crate; this adds only timers, worker threads and what is shown. The app supplies the concrete
//! pieces through [`UpdateServices`] (the ports) and calls [`Updater::start`], then [`Updater::quit`]
//! as the window closes.

mod actions;
mod check;
mod events;
mod install;
mod quit;
mod schedule;
mod services;
mod settings;
mod startup;
mod state;
mod uninstall;
mod updater;
mod view;
mod wiring;

pub mod rules;

pub use quit::{QuitPlan, Restart};
pub use services::{ElevatedRun, HttpFactory, NewerData, OldCopy, Purpose, UpdateServices};
pub use settings::{Settings, SharedSettings};
pub use updater::{Updater, wire};
