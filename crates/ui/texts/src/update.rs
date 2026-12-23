/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.886482
+ Revised: 	2026/12/23 21:48:17.824729
*/

//! The updater's sentences, in each interface language: the Settings lines, the banner and the
//! problems. The program's name is never translated, and a system's own words (a disk error, the
//! administrator's detail) are logged by the updater, never shown here.

mod administrator;
mod banner;
mod problems;
mod reasons;
mod status;
mod words;

pub use banner::{downloading, installed, installing, offer, old_copy, updated};
pub use problems::{
    checksum_refused, download_failed, old_copy_declined, old_copy_failed, old_copy_not_removed, replace_failed,
    restart_failed, setup_not_started, setup_stopped, signature_refused,
};
pub use reasons::mebibytes;
pub use status::{check_failed, status_line, version_line};
