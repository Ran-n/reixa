/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.996973
+ Revised: 	2026/12/24 23:47:31.557634
*/

//! What the app needs from Windows: the installed-app record, replacing the running program,
//! administrator rights, the console, and the installer's running mark. Knows nothing of releases or signatures.

mod console;
mod elevate;
mod error_box;
mod fresh;
mod launch;
mod leftovers;
mod probe;
mod process;
mod record;
mod replace;
mod running_mark;
mod swap;

pub use console::attach_parent_console;
pub use elevate::{ERROR_CANCELLED, ERROR_REFUSED_BY_POLICY, run_elevated};
pub use error_box::show_error_box;
pub use fresh::{copy_fresh, create_fresh};
pub use launch::{launch_detached, launch_detached_pid, launch_detached_with_temp};
pub use leftovers::remove_leftovers;
pub use probe::probe_beside;
pub use process::{ProcessState, process_since};
pub use record::{RecordFields, UninstallEntry};
pub use replace::{replace_program, schedule_removal};
pub use running_mark::RunningMark;
pub use swap::{StdOps, SwapOps, sibling, swap_in};
