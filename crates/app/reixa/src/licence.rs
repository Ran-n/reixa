/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:47:54.988092
+ Revised: 	2026/12/23 22:16:49.563356
*/

//! The licence, through Clavren, Breren's licence server: which server and keys this build trusts, and what
//! the window shows for each answer. Without a valid licence the keeper holds no window.

use std::sync::Arc;
use std::time::Duration;

use clavren_client::{Client, Config, Outcome, Temporary, trusted_keys};
use jiff::tz::TimeZone;
use reixa_ui_shared::{Licence, ReixaWindow};
use reixa_ui_texts::Language;
use reixa_ui_texts::licence::{self as words, Day, Kind, Notice};
use slint::{ComponentHandle as _, Global as _};

pub const SERVER: &str = "https://clavren.breren.com";
/// The product code on the server.
pub const PRODUCT: &str = "reixa";
const VENDOR: &str = "Breren";
/// The server's public keys: the one in use and the next, so that it can change without locking anyone out.
pub const KEYS: &[(&str, &str)] =
    &[("v1", "j3nwtuQyGUnpr2MY888Pjx4OM92Zk5hVjNbG1vAamug"), ("v2", "ZHQ5452QCdy6syIlT7OfwNQLyPRKw_JB6DWQRkZUe2s")];
/// From here on the window asks to connect.
const SOON: i64 = 5 * 24 * 3600;

/// An answer of the licence client, or why there is none.
pub type Answer = Result<Outcome, Notice>;
/// Takes an answer from any thread to the interface.
pub type Tell = fn(Answer);

/// The client of this account, whose state Windows protects.
#[must_use]
pub fn client() -> Arc<Client> {
    let keys = trusted_keys(KEYS).expect("a test reads these same keys");
    Arc::new(Client::for_windows(Config::new(PRODUCT, keys, env!("CARGO_PKG_VERSION")), SERVER, VENDOR))
}

pub fn connect(window: &ReixaWindow, client: &Arc<Client>, tell: Tell) {
    let page = Licence::get(window);
    page.set_key_page(client.get_key_url().into());
    let (c, w) = (Arc::clone(client), window.as_weak());
    page.on_activate(move |key| {
        let (client, key) = (Arc::clone(&c), key.to_string());
        work(&w, tell, move || {
            client.activate(&key).map_err(|error| {
                log::error!("the licence couldn't be saved: {error}");
                Notice::NotSaved
            })
        });
    });
    let (c, w) = (Arc::clone(client), window.as_weak());
    page.on_check(move || {
        let client = Arc::clone(&c);
        work(&w, tell, move || client.check().map_err(|failure| unanswered(&failure)));
    });
}

/// Asks the server away from the interface's thread.
fn work(window: &slint::Weak<ReixaWindow>, tell: Tell, ask: impl FnOnce() -> Answer + Send + 'static) {
    let Some(window) = window.upgrade() else { return };
    Licence::get(&window).set_busy(true);
    let started = std::thread::Builder::new().name("reixa-licence".into()).spawn(move || tell(ask()));
    if let Err(error) = started {
        log::error!("the licence can't be checked: {error}");
        tell(Err(Notice::NotConfirmed));
    }
}

fn unanswered(failure: &Temporary) -> Notice {
    log::warn!("the licence check got no answer: {failure}");
    match failure {
        Temporary::RateLimited(wait) => Notice::Wait { minutes: minutes(*wait) },
        Temporary::Storage(_) => Notice::NotSaved,
        Temporary::Unreachable(_) | Temporary::Server(_) => Notice::NotConfirmed,
    }
}

/// Rounded up: "in 0 min" would be wrong.
fn minutes(wait: Duration) -> u64 {
    wait.as_secs().div_ceil(60).max(1)
}

/// What the licence screen says, or `None` when Reixa may run.
#[must_use]
pub fn notice(outcome: &Outcome) -> Option<Notice> {
    Some(match outcome {
        Outcome::Licensed { .. } => return None,
        // Reixa takes no applications, so the last two never come
        Outcome::NeedsActivation | Outcome::ApplicationPending | Outcome::ApplicationRejected { .. } => {
            Notice::AskForKey
        }
        Outcome::InvalidKey => Notice::InvalidKey,
        Outcome::AlreadyActivatedElsewhere => Notice::InUseElsewhere,
        Outcome::Revoked => Notice::Revoked,
        Outcome::Expired { at } => Notice::Ended(at.map(|at| day(at.timestamp()))),
        Outcome::ProductUnavailable => Notice::Withdrawn,
        Outcome::NeedsCheck => Notice::NeedsInternet,
        Outcome::RateLimited { retry_after } => Notice::Wait { minutes: minutes(*retry_after) },
        Outcome::Unreachable => Notice::Unreachable,
    })
}

/// The day of a moment, on this computer's calendar.
fn day(seconds: i64) -> Day {
    let on =
        jiff::Timestamp::from_second(seconds).unwrap_or(jiff::Timestamp::MAX).to_zoned_datetime(TimeZone::system());
    Day { year: on.year(), month: on.month(), day: on.day() }
}

/// Draws where the licence stands, and what the last answer said.
pub fn draw(window: &ReixaWindow, status: &Outcome, answer: &Answer, language: Language) {
    let page = Licence::get(window);
    page.set_busy(false);
    page.set_help(words::help(language).into());
    page.set_licensed(status.is_licensed());
    let said = match answer {
        Ok(outcome) => notice(outcome),
        Err(notice) => Some(notice.clone()),
    };
    let calm = matches!(said, Some(Notice::AskForKey | Notice::NeedsInternet));
    page.set_problem(said.is_some() && !calm);
    page.set_notice(said.map(|n| words::notice(language, &n)).unwrap_or_default().into());
    page.set_can_check(!matches!(status, Outcome::NeedsActivation | Outcome::Revoked));
    if let Outcome::Licensed { licence_expires_at, offline_until, test } = status {
        let kind = if *test { Kind::Test } else { Kind::Real };
        page.set_key("".into());
        page.set_standing(words::standing(language, kind, licence_expires_at.map(|at| day(at.timestamp()))).into());
        let until = offline_until.timestamp();
        let soon = until - jiff::Timestamp::now().as_second() < SOON;
        let text = if soon { words::connect_soon } else { words::offline };
        page.set_offline(text(language, day(until)).into());
        page.set_soon(soon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_keys_are_read() {
        assert_eq!(trusted_keys(KEYS).map(|k| k.len()), Some(2));
    }

    #[test]
    fn only_a_valid_licence_says_nothing() {
        let at = chrono::DateTime::from_timestamp(1_800_000_000, 0).expect("a moment");
        let valid = Outcome::Licensed { licence_expires_at: None, offline_until: at, test: false };
        assert_eq!(notice(&valid), None);
        for refused in [Outcome::NeedsActivation, Outcome::InvalidKey, Outcome::Revoked, Outcome::NeedsCheck] {
            assert!(notice(&refused).is_some(), "{refused:?}");
        }
        let wait = Outcome::RateLimited { retry_after: Duration::from_secs(61) };
        assert_eq!(notice(&wait), Some(Notice::Wait { minutes: 2 }));
    }

    #[test]
    #[ignore = "goes online to clavren.breren.com, with the test licence in REIXA_LICENCE_TEST_KEY"]
    fn the_test_licence_is_accepted_by_the_real_server() {
        use clavren_client::{clock::SystemClock, store::MemoryStore, transport::HttpTransport};
        let key = std::env::var("REIXA_LICENCE_TEST_KEY").expect("REIXA_LICENCE_TEST_KEY holds the test licence");
        let mut config = Config::new(PRODUCT, trusted_keys(KEYS).expect("the keys"), env!("CARGO_PKG_VERSION"));
        config.device_name = format!("{} (live test)", config.device_name);
        let store = Box::new(MemoryStore::default());
        let client = Client::new(config, store, Box::new(HttpTransport::new(SERVER)), Box::new(SystemClock));
        let activated = client.activate(&key).expect("an answer that can be kept");
        assert!(matches!(activated, Outcome::Licensed { test: true, .. }), "{activated:?}");
        assert!(client.check().expect("an answer").is_licensed());
    }
}
