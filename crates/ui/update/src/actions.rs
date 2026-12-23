/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:17.073994
+ Revised: 	2026/12/23 21:48:19.271445
*/

//! The user's own choices on the banner and in Settings: skip a version, hide an offer, hide an
//! update's note or a problem. Each saves what it must and redraws.

use reixa_update::Status;

use crate::updater::Updater;

impl Updater {
    /// Skip this version: quiet about it, and about older ones, until a newer one is out. Saved.
    pub fn skip(&self) {
        let Some(version) = self.offer_version() else { return };
        self.core.save(|settings| settings.skipped_version = Some(version.to_string()));
        {
            let mut state = self.core.state.borrow_mut();
            state.offer = None;
            if let Some(recorded) = &mut state.status
                && matches!(recorded.status, Status::Available(_))
            {
                recorded.status = Status::Skipped(version);
            }
        }
        self.show();
    }

    /// ×, on the offer: hidden until the next start or until another version is offered.
    pub fn dismiss(&self) {
        {
            let mut state = self.core.state.borrow_mut();
            state.dismissed = state.offer.as_ref().map(|offer| offer.release.version.clone());
        }
        self.show();
    }

    /// ×, on "Updated to …": gone for this run, and the next start doesn't say it again.
    pub fn dismiss_updated(&self) {
        self.core.state.borrow_mut().updated = None;
        self.show();
    }

    /// ×, on a problem: gone until the next failure.
    pub fn dismiss_problem(&self) {
        self.core.state.borrow_mut().problem = None;
        self.show();
    }
}
