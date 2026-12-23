/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.821863
+ Revised: 	2026/12/23 21:47:59.896045
*/

//! The helper's tests, split by concern: the fixtures, the success path, and the refusals.

mod refusals;
mod setup;
mod swapping;
mod world;

use super::HelperExit;

#[test]
fn the_exit_codes_are_zero_one_and_three() {
    assert_eq!(HelperExit::Done.code(), 0);
    assert_eq!(HelperExit::Failed.code(), 1);
    assert_eq!(HelperExit::Swapped.code(), 3);
}
