/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.189001
+ Revised: 	2026/12/23 21:47:57.429509
*/

use proptest::prelude::*;

use super::*;

fn decide_one(current: &str, answer: Result<Release, ReleaseError>) -> Status {
    decide(PORTABLE, &version(current), None, vec![("GitHub".to_owned(), answer)])
}

#[test]
fn newer_is_available_with_its_three_files() {
    let Status::Available(offer) = decide_one("1.0.0", Ok(release("1.1.0", "gh", &[]))) else { panic!() };
    assert_eq!(offer.binary.name, "reixa-1.1.0-windows-x86_64-portable.exe");
    assert_eq!(offer.checksum.name, "reixa-1.1.0-windows-x86_64-portable.exe.b3");
    assert_eq!(offer.signature.name, "reixa-1.1.0-windows-x86_64-portable.exe.minisig");
}

#[test]
fn an_installed_copy_is_offered_the_setup() {
    let answers = vec![("GitHub".to_owned(), Ok(release("1.1.0", "gh", &[])))];
    let Status::Available(offer) = decide(SETUP, &version("1.0.0"), None, answers) else { panic!() };
    assert_eq!(offer.binary.name, "reixa-1.1.0-windows-x86_64-setup.exe");
    assert_eq!(offer.checksum.name, "reixa-1.1.0-windows-x86_64-setup.exe.b3");
    assert_eq!(offer.signature.name, "reixa-1.1.0-windows-x86_64-setup.exe.minisig");
}

#[test]
fn an_installed_copy_without_a_setup_gets_no_build() {
    let mut answer = release("1.1.0", "gh", &[]);
    answer.assets.retain(|asset| !asset.name.contains("-setup."));
    let answers = vec![("GitHub".to_owned(), Ok(answer))];
    assert_eq!(decide(SETUP, &version("1.0.0"), None, answers), Status::NoBuild(version("1.1.0")));
}

#[test]
fn same_or_older_is_up_to_date() {
    assert_eq!(decide_one("1.1.0", Ok(release("1.1.0", "gh", &[]))), Status::UpToDate);
    assert_eq!(decide_one("1.2.0", Ok(release("1.1.0", "gh", &[]))), Status::UpToDate);
}

#[test]
fn a_missing_file_means_no_build() {
    for missing in ["portable.exe", ".b3", ".minisig"] {
        let mut answer = release("1.1.0", "gh", &[missing]);
        if missing == "portable.exe" {
            answer.assets.retain(|asset| !asset.name.ends_with("portable.exe"));
        }
        assert_eq!(decide_one("1.0.0", Ok(answer)), Status::NoBuild(version("1.1.0")), "{missing}");
    }
}

#[test]
fn an_older_format_signature_alone_is_no_build() {
    assert_eq!(decide_one("1.0.0", Ok(release("1.1.0", "gh", &[".minisig"]))), Status::NoBuild(version("1.1.0")));
}

#[test]
fn skipped_until_a_newer_one() {
    let skip = version("1.1.0");
    let decide_skipping = |text| {
        decide(PORTABLE, &version("1.0.0"), Some(&skip), vec![("GitHub".to_owned(), Ok(release(text, "gh", &[])))])
    };
    assert_eq!(decide_skipping("1.1.0"), Status::Skipped(version("1.1.0")));
    assert!(matches!(decide_skipping("1.1.1"), Status::Available(_)));
}

#[test]
fn pre_releases_reach_only_pre_release_users() {
    assert_eq!(decide_one("1.0.0", Ok(release("1.1.0-rc.1", "gh", &[]))), Status::UpToDate);
    assert!(matches!(decide_one("1.1.0-beta.1", Ok(release("1.1.0-rc.1", "gh", &[]))), Status::Available(_)));
    assert!(matches!(decide_one("1.1.0-rc.1", Ok(release("1.1.0", "gh", &[]))), Status::Available(_)));
}

proptest! {
    #[test]
    fn offered_only_when_newer_and_pre_release_rule_holds(
        a in (0u64..4, 0u64..4, 0u64..4, prop::option::of(0u64..3)),
        b in (0u64..4, 0u64..4, 0u64..4, prop::option::of(0u64..3)),
    ) {
        let make = |(major, minor, patch, pre): (u64, u64, u64, Option<u64>)| {
            let mut v = Version::new(major, minor, patch);
            if let Some(n) = pre { v.pre = semver::Prerelease::new(&format!("rc.{n}")).unwrap(); }
            v
        };
        let (candidate, current) = (make(a), make(b));
        let offered = is_offered(&candidate, &current);
        if offered {
            prop_assert!(candidate > current);
            prop_assert!(candidate.pre.is_empty() || !current.pre.is_empty());
        } else {
            prop_assert!(candidate <= current || (!candidate.pre.is_empty() && current.pre.is_empty()));
        }
    }
}

#[test]
fn one_source_down_either_way() {
    let down = || Err(ReleaseError::Http(reixa_network::HttpError::Status(503)));
    for answers in [
        vec![("GitHub".to_owned(), down()), ("GitLab".to_owned(), Ok(release("1.1.0", "gl", &[])))],
        vec![("GitHub".to_owned(), Ok(release("1.1.0", "gh", &[]))), ("GitLab".to_owned(), down())],
    ] {
        assert!(matches!(decide(PORTABLE, &version("1.0.0"), None, answers), Status::Available(_)));
    }
}

#[test]
fn the_newest_wins_and_a_tie_goes_to_the_first() {
    let newest = decide(
        PORTABLE,
        &version("1.0.0"),
        None,
        vec![
            ("GitHub".to_owned(), Ok(release("1.1.0", "gh", &[]))),
            ("GitLab".to_owned(), Ok(release("1.2.0", "gl", &[]))),
        ],
    );
    let Status::Available(offer) = newest else { panic!() };
    assert_eq!(offer.release.version, version("1.2.0"));
    assert!(offer.binary.url.starts_with("https://gl/"));

    let tie = decide(
        PORTABLE,
        &version("1.0.0"),
        None,
        vec![
            ("GitHub".to_owned(), Ok(release("1.2.0", "gh", &[]))),
            ("GitLab".to_owned(), Ok(release("1.2.0", "gl", &[]))),
        ],
    );
    let Status::Available(offer) = tie else { panic!() };
    assert!(offer.binary.url.starts_with("https://gh/"));
}

#[test]
fn both_down_reports_both_reasons_in_order() {
    let status = decide(
        PORTABLE,
        &version("1.0.0"),
        None,
        vec![
            ("GitHub".to_owned(), Err(ReleaseError::Http(reixa_network::HttpError::Status(429)))),
            ("GitLab".to_owned(), Err(ReleaseError::Http(reixa_network::HttpError::Timeout))),
        ],
    );
    assert_eq!(
        status,
        Status::Failed(vec![
            ("GitHub".to_owned(), ReleaseError::Http(reixa_network::HttpError::Status(429))),
            ("GitLab".to_owned(), ReleaseError::Http(reixa_network::HttpError::Timeout)),
        ])
    );
}

#[test]
fn a_newer_release_without_files_does_not_hide_an_older_installable_one() {
    let answers = vec![
        ("GitHub".to_owned(), Ok(release("1.2.0", "gh", &["portable.exe"]))),
        ("GitLab".to_owned(), Ok(release("1.1.0", "gl", &[]))),
    ];
    let Status::Available(offer) = decide(PORTABLE, &version("1.0.0"), None, answers) else {
        panic!("the older complete release should be offered")
    };
    assert_eq!(offer.release.version, version("1.1.0"));
}

#[test]
fn a_stable_release_is_offered_past_a_newer_pre_release_on_another_forge() {
    let answers = vec![
        ("GitHub".to_owned(), Ok(release("1.1.0-rc.1", "gh", &[]))),
        ("GitLab".to_owned(), Ok(release("1.0.5", "gl", &[]))),
    ];
    let Status::Available(offer) = decide(PORTABLE, &version("1.0.0"), None, answers) else {
        panic!("the stable release should be offered")
    };
    assert_eq!(offer.release.version, version("1.0.5"));
}
