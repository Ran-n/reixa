/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.466585
+ Revised: 	2026/12/23 21:47:58.243094
*/

use super::*;

#[test]
fn oversize_declared_or_actual_is_refused() {
    let f = fixture();
    let small = Limits { max_bytes: 1000, ..Limits::default() };
    assert_eq!(f.run(small, &AtomicBool::new(false)).err(), Some(DownloadError::TooLarge));
    // The server declares a size over the limit; it is refused before any body is read.
    f.forge.route(BIN, Reply::ok(program()).declaring(2000));
    assert_eq!(f.run(small, &AtomicBool::new(false)).err(), Some(DownloadError::TooLarge));
    assert_eq!(f.files_left(), 0);
}

#[test]
fn cancel_deletes_the_file() {
    let f = fixture();
    f.forge.route(BIN, Reply::ok(program()).paced(1000, Duration::from_millis(20)));
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    assert_eq!(f.run(Limits::default(), &cancel).err(), Some(DownloadError::Cancelled));
    assert_eq!(f.files_left(), 0);
}

#[test]
fn a_stalled_download_is_given_up() {
    let f = fixture();
    f.forge.route(BIN, Reply::hanging().declaring(300_000));
    let limits = Limits { stall: Duration::from_millis(600), ..Limits::default() };
    assert_eq!(f.run(limits, &AtomicBool::new(false)).err(), Some(DownloadError::Stalled));
    assert_eq!(f.files_left(), 0);
}

#[test]
fn a_slow_download_runs_out_of_time() {
    let f = fixture();
    f.forge.route(BIN, Reply::ok(program()).paced(1000, Duration::from_millis(20)));
    let limits = Limits { total: Duration::from_millis(400), ..Limits::default() };
    assert_eq!(f.run(limits, &AtomicBool::new(false)).err(), Some(DownloadError::TookTooLong));
    assert_eq!(f.files_left(), 0);
}

#[test]
fn a_truncated_body_is_refused() {
    let f = fixture();
    f.forge.route(BIN, Reply::ok(program()[..1000].to_vec()).declaring(300_000));
    assert!(matches!(f.run(Limits::default(), &AtomicBool::new(false)).err(), Some(DownloadError::Truncated)));
    assert_eq!(f.files_left(), 0);
}
