/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.616516
+ Revised: 	2026/12/23 21:48:20.074298
*/

//! When the next automatic check is due, and the watch for a database from a newer version. Each
//! timer is stopped by its generation: a timer planned before a change of schedule does nothing.

use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use reixa_update::{Build, next_check_at};

use crate::rules::{CheckOrigin, NEWER_DATA_POLL};
use crate::updater::Updater;

impl Updater {
    /// Plans the next automatic check; any earlier plan stops counting. No timer when automatic
    /// checks are off (the user's switch, the test driver, or a build from source).
    pub(crate) fn schedule(&self) {
        let generation = {
            let mut state = self.core.state.borrow_mut();
            state.generation += 1;
            state.generation
        };
        self.core.timers.borrow_mut().schedule = None;
        if !self.automatic() {
            return;
        }
        let wait = self.wait_for_next_check();
        let weak = Rc::downgrade(&self.core);
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::SingleShot, wait, move || {
            let Some(core) = weak.upgrade() else { return };
            let updater = Updater { core };
            if updater.core.state.borrow().generation == generation {
                updater.check(CheckOrigin::Timer);
            }
        });
        self.core.timers.borrow_mut().schedule = Some(timer);
    }

    /// Whether automatic checks run at all for this copy and this user.
    fn automatic(&self) -> bool {
        self.core.services.automatic_checks
            && self.core.services.build != Build::Source
            && self.core.settings.read(|settings| settings.check_automatically)
    }

    /// How long until the next automatic check, from the saved last check and any failure since.
    fn wait_for_next_check(&self) -> Duration {
        let now = self.now().as_second();
        let last = self.core.settings.read(|settings| settings.last_check);
        let (failed, earliest) = {
            let state = self.core.state.borrow();
            (state.failed_at, state.earliest)
        };
        let due = next_check_at(last, failed, now, earliest);
        Duration::from_secs(u64::try_from(due.saturating_sub(now)).unwrap_or(0))
    }

    /// Polls the newer-data flag; a raised one starts the check for newer data.
    pub(crate) fn watch_newer_data(&self) {
        let weak = Rc::downgrade(&self.core);
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::Repeated, NEWER_DATA_POLL, move || {
            let Some(core) = weak.upgrade() else { return };
            if core.services.newer_data.swap(false, Ordering::SeqCst) {
                Updater { core }.newer_data();
            }
        });
        self.core.timers.borrow_mut().newer = Some(timer);
    }
}
