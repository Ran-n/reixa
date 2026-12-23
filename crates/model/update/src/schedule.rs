/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.836397
+ Revised: 	2026/12/23 21:48:04.168442
*/

//! When the next automatic check is due.

use std::time::Duration;

/// The first automatic check waits this long after the window opens, so it doesn't compete with start-up.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(60);
/// After a successful check.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// After a failed one.
pub const RETRY_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Seconds since the epoch when the next automatic check is due.
///
/// `last_success` is the last successful check; `failed_at` a failure since then; `earliest` the
/// soonest a check may run (start-up plus [`FIRST_CHECK_DELAY`]). A last check in the future
/// (the clock was set back) waits at most one interval.
pub fn next_check_at(last_success: Option<i64>, failed_at: Option<i64>, now: i64, earliest: i64) -> i64 {
    let seconds = |interval: Duration| i64::try_from(interval.as_secs()).unwrap_or(i64::MAX);
    let after_success = match last_success {
        None => earliest,
        Some(at) if at > now => now.saturating_add(seconds(CHECK_INTERVAL)),
        Some(at) => at.saturating_add(seconds(CHECK_INTERVAL)),
    };
    let due = match failed_at {
        // A failure since the last success always waits a full retry interval: the daily check it
        // replaced is already due, and taking that would retry at once, again and again.
        Some(at) if last_success.is_none_or(|success| at >= success) => {
            at.min(now).saturating_add(seconds(RETRY_INTERVAL))
        }
        _ => after_success,
    };
    due.max(earliest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000_000;
    const DAY: i64 = 24 * 60 * 60;
    const HOUR: i64 = 60 * 60;
    const EARLIEST: i64 = NOW + 60;

    #[test]
    fn never_checked_runs_a_minute_after_start() {
        assert_eq!(next_check_at(None, None, NOW, EARLIEST), EARLIEST);
    }

    #[test]
    fn a_day_after_the_last_success_but_never_before_the_start_delay() {
        assert_eq!(next_check_at(Some(NOW - HOUR), None, NOW, NOW), NOW - HOUR + DAY);
        assert_eq!(next_check_at(Some(NOW - 2 * DAY), None, NOW, EARLIEST), EARLIEST);
    }

    #[test]
    fn an_hour_after_a_failure() {
        assert_eq!(next_check_at(Some(NOW - 2 * HOUR), Some(NOW), NOW, NOW), NOW + HOUR);
        assert_eq!(next_check_at(None, Some(NOW), NOW, NOW), NOW + HOUR);
    }

    #[test]
    fn a_failed_overdue_daily_check_waits_an_hour_not_zero() {
        assert_eq!(next_check_at(Some(NOW - 2 * DAY), Some(NOW), NOW, EARLIEST), NOW + HOUR);
        assert_eq!(next_check_at(None, Some(NOW + 5), NOW + 10, EARLIEST), NOW + 5 + HOUR);
    }

    #[test]
    fn a_failure_before_the_last_success_doesnt_count() {
        assert_eq!(next_check_at(Some(NOW), Some(NOW - 10), NOW, NOW), NOW + DAY);
    }

    #[test]
    fn a_last_check_in_the_future_waits_at_most_one_interval() {
        assert_eq!(next_check_at(Some(NOW + 30 * DAY), None, NOW, NOW), NOW + DAY);
    }
}
