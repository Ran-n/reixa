/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:14.127604
+ Revised: 	2026/12/24 17:44:25.852313
*/

#![cfg(windows)]
use reixa_windows::instance::{Instance, Request, Show, ask_to_quit};
use reixa_windows::{autostart, monitors, windows};

#[test]
fn one_monitor_is_primary_and_each_area_is_inside_its_bounds() {
    let all = monitors::connected();
    assert_eq!(all.iter().filter(|m| m.primary).count(), 1);
    assert!(all.iter().all(|m| m.area.0 >= m.bounds.0 && m.area.3 <= m.bounds.3 && m.name.starts_with(r"\\.\")));
}

#[test]
fn listing_windows_leaves_out_this_program() {
    let own = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
    assert!(windows::open().iter().all(|w| w.app != own && w.handle != 0));
}

#[test]
fn a_status_symbol_is_not_part_of_the_title() {
    assert_eq!(windows::without_symbol("◐ sw 1"), "sw 1");
    assert_eq!(windows::without_symbol("✳ web "), "web");
    assert_eq!(windows::without_symbol("(3) Inbox"), "(3) Inbox");
    assert_eq!(windows::without_symbol("◐"), "");
}

#[test]
fn only_one_copy_runs_and_a_second_start_calls_it() {
    let name = format!("reixa-test-{}", std::process::id());
    assert!(!ask_to_quit(&name), "nothing runs yet");
    let first = Instance::claim(&name, Show::Window).expect("the first copy");
    assert!(Instance::claim(&name, Show::Window).is_none());
    assert_eq!(first.wait_for_request(), Some(Request::Show));
    assert!(ask_to_quit(&name));
    assert_eq!(first.wait_for_request(), Some(Request::Quit));
    drop(first);
    assert!(Instance::claim(&name, Show::Nothing).is_some());
}

#[test]
fn starting_with_windows_can_be_set_and_removed() {
    let name = format!("reixa-test-{}", std::process::id());
    autostart::set(&name, Some("\"C:\\x.exe\" --minimized")).unwrap();
    assert_eq!(autostart::command(&name).as_deref(), Some("\"C:\\x.exe\" --minimized"));
    autostart::set(&name, None).unwrap();
    assert_eq!(autostart::command(&name), None);
    autostart::set(&name, None).unwrap();
}

#[test]
fn shortcuts_are_read_as_written() {
    use reixa_windows::events::{ALT, CTRL, Keys, WIN};
    assert_eq!(Keys::parse("Ctrl+Alt+P"), Some(Keys { held: CTRL | ALT, key: 0x50 }));
    assert_eq!(Keys::parse("win + F12"), Some(Keys { held: WIN, key: 0x7b }));
    for bad in ["", "P", "Ctrl+", "Ctrl+F25", "Hyper+P"] {
        assert_eq!(Keys::parse(bad), None, "{bad}");
    }
}

#[test]
fn a_second_key_asks_to_change_places() {
    use reixa_windows::events::{HeldKey, Landing};
    let landing = |key: HeldKey, held: &[HeldKey]| key.landing(|k| k == HeldKey::None || held.contains(&k));
    for (key, second) in
        [(HeldKey::Shift, HeldKey::Ctrl), (HeldKey::Ctrl, HeldKey::Shift), (HeldKey::Alt, HeldKey::Shift)]
    {
        assert_eq!(landing(key, &[]), Landing::Plain);
        assert_eq!(landing(key, &[second]), Landing::Plain, "the second key alone");
        assert_eq!(landing(key, &[key]), Landing::Join);
        assert_eq!(landing(key, &[key, second]), Landing::Swap);
    }
    assert_eq!(landing(HeldKey::None, &[]), Landing::Join);
    assert_eq!(landing(HeldKey::None, &[HeldKey::Ctrl]), Landing::Swap);
}

#[test]
fn a_move_is_told_from_a_resize_and_a_click() {
    use reixa_windows::events::{was_carried, was_moved};
    let before = (100, 100, 400, 300);
    assert!(was_moved(before, (150, 100, 450, 300)), "sideways only");
    assert!(was_moved(before, (4000, 200, 4450, 500)), "to a monitor with another scale");
    assert!(!was_moved(before, before), "a click on the title bar");
    assert!(!was_moved(before, (100, 100, 500, 300)), "the right edge");
    assert!(!was_moved(before, (50, 80, 400, 300)), "the top left corner");
    assert!(was_carried(before, (200, 112), (900, 500)), "its outline, by the title bar");
    assert!(!was_carried(before, (200, 112), (202, 113)), "a click");
    assert!(!was_carried(before, (398, 200), (600, 200)), "the outline of a resize");
}
