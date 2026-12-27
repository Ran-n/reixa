/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.836397
+ Revised: 	2026/12/27 01:44:14.114458
*/

//! When the next automatic check is due. Only this run's own checks count: every start checks, however recent the last
//! check of an earlier run was, so whoever opens the app hears of a new version within seconds.

use std::time::Duration;

/// The first automatic check waits this long after the start.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(2);
/// After an answer.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// After a failure, or a release that is still going up.
pub const RETRY_INTERVAL: Duration = Duration::from_secs(15 * 60);

/// How a check ended, for planning the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Answered,
    /// It failed, or the newer version has no build for this system yet.
    AskSoon,
}

/// Seconds since the epoch when the next automatic check is due, from when this run's last check ended. `earliest` is
/// the soonest one may run (start-up plus [`FIRST_CHECK_DELAY`]). A check in the future (the clock was set back) waits
/// at most one interval.
pub fn next_check_at(last: Option<(i64, Ended)>, now: i64, earliest: i64) -> i64 {
    let Some((at, ended)) = last else { return earliest };
    let wait = match ended {
        Ended::Answered => CHECK_INTERVAL,
        Ended::AskSoon => RETRY_INTERVAL,
    };
    let wait = i64::try_from(wait.as_secs()).unwrap_or(i64::MAX);
    at.min(now).saturating_add(wait).max(earliest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000_000;
    const MINUTE: i64 = 60;

    #[test]
    fn every_start_checks_as_soon_as_it_may() {
        assert_eq!(next_check_at(None, NOW, NOW + 2), NOW + 2);
    }

    #[test]
    fn an_hour_after_an_answer_and_a_quarter_after_a_failure() {
        assert_eq!(next_check_at(Some((NOW, Ended::Answered)), NOW, NOW), NOW + 60 * MINUTE);
        assert_eq!(next_check_at(Some((NOW, Ended::AskSoon)), NOW, NOW), NOW + 15 * MINUTE);
        assert_eq!(next_check_at(Some((NOW - 10 * MINUTE, Ended::AskSoon)), NOW, NOW), NOW + 5 * MINUTE);
    }

    #[test]
    fn a_time_that_passed_meanwhile_is_due_at_once() {
        assert!(next_check_at(Some((NOW - 90 * MINUTE, Ended::Answered)), NOW, NOW - 100 * MINUTE) <= NOW);
    }

    #[test]
    fn a_check_in_the_future_waits_at_most_one_interval() {
        assert_eq!(next_check_at(Some((NOW + 999 * MINUTE, Ended::Answered)), NOW, NOW), NOW + 60 * MINUTE);
    }
}
