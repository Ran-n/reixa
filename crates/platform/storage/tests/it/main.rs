/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:23.864866
+ Revised: 	2026/12/23 13:01:53.044143
*/

use reixa_storage::{Loaded, load, save};

#[test]
fn a_file_round_trips_and_a_damaged_one_is_kept_aside() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("new/reixa.json");
    assert!(matches!(load::<Vec<u8>>(&file).unwrap(), Loaded::Missing));
    save(&file, &vec![1u8, 2]).unwrap();
    save(&file, &vec![3u8]).unwrap();
    assert!(matches!(load::<Vec<u8>>(&file).unwrap(), Loaded::Found(v) if v == [3]));
    std::fs::write(&file, "{").unwrap();
    let Loaded::Damaged(aside) = load::<Vec<u8>>(&file).unwrap() else { panic!("not noticed") };
    assert_eq!((std::fs::read_to_string(aside).unwrap(), file.exists()), ("{".into(), false));
}
