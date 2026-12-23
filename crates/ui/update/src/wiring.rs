/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.102662
+ Revised: 	2026/12/23 21:48:21.799060
*/

//! Connects the Update global's callbacks to the updater: one closure per button or switch, each
//! doing what it asks on the UI thread.

use reixa_ui_shared::{ReixaWindow, Update};
use slint::ComponentHandle;

use crate::rules::{AutoCheck, CheckOrigin};
use crate::updater::Updater;

/// Connects every callback of the Update global to the updater.
pub(crate) fn connect(window: &ReixaWindow, updater: &Updater) {
    let update = window.global::<Update>();
    let u = updater.clone();
    update.on_check_now(move || u.check(CheckOrigin::User));
    let u = updater.clone();
    update.on_set_automatic(move |on| u.set_automatic(if on { AutoCheck::On } else { AutoCheck::Off }));
    let u = updater.clone();
    update.on_stop_skipping(move || u.stop_skipping());
    let u = updater.clone();
    update.on_install(move || u.update_and_restart());
    let u = updater.clone();
    update.on_restart_now(move || u.restart_now());
    let u = updater.clone();
    update.on_cancel(move || u.cancel());
    let u = updater.clone();
    update.on_skip(move || u.skip());
    let u = updater.clone();
    update.on_dismiss(move || u.dismiss());
    let u = updater.clone();
    update.on_dismiss_updated(move || u.dismiss_updated());
    let u = updater.clone();
    update.on_dismiss_problem(move || u.dismiss_problem());
    let u = updater.clone();
    update.on_remove_old_copy(move || u.remove_old_copy());
    let u = updater.clone();
    update.on_dismiss_old_copy(move || u.dismiss_old_copy());
}
