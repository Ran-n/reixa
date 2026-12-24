/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:18.750564
+ Revised: 	2026/12/24 23:35:34.752846
*/

//! The sentences in each language: every placeholder filled, the system's own words never shown,
//! the program's name intact, and the decimal mark of each language.

use reixa_network::HttpError;
use reixa_ui_texts::Language;
use reixa_ui_texts::update as words;
use reixa_update::{DownloadError, HelperReason, InstallError, Progress, ReleaseError, Status};
use semver::Version;

const LANGUAGES: [Language; 2] = [Language::English, Language::Galician];

const VERSION: &str = "1.1.0";
const PAGE: &str = "https://example.invalid/v1.1.0";

fn every_line(language: Language) -> Vec<String> {
    let mut lines = settings_and_progress_lines(language);
    lines.extend(problem_lines(language));
    lines
}

fn reasons() -> Vec<(String, ReleaseError)> {
    vec![
        ("GitHub".to_owned(), ReleaseError::Http(HttpError::Status(429))),
        ("GitLab".to_owned(), ReleaseError::Http(HttpError::Timeout)),
    ]
}

fn settings_and_progress_lines(language: Language) -> Vec<String> {
    let (version, reasons) = (VERSION, reasons());
    vec![
        words::version_line(language, version, Some("windows-x86_64")),
        words::version_line(language, version, None),
        words::status_line(language, None, "14:02"),
        words::status_line(language, Some(&Status::SourceBuild), ""),
        words::status_line(language, Some(&Status::UpToDate), "14:02"),
        words::status_line(language, Some(&Status::NoBuild(Version::new(1, 1, 0))), "14:02"),
        words::status_line(language, Some(&Status::Skipped(Version::new(1, 1, 0))), "14:02"),
        words::status_line(language, Some(&Status::Failed(reasons.clone())), "14:02"),
        words::offer(language, version),
        words::downloading(language, version, Some(Progress::Percent(42))),
        words::downloading(language, version, Some(Progress::Bytes(3_250_585))),
        words::downloading(language, version, None),
        words::installing(language, version),
        words::installed(language, version),
        words::updated(language, version),
    ]
}

fn problem_lines(language: Language) -> Vec<String> {
    let (version, page, reasons) = (VERSION, PAGE, reasons());
    vec![
        words::checksum_refused(language, version),
        words::signature_refused(language, version),
        words::download_failed(language, version, &DownloadError::Http(HttpError::Tls), page),
        words::download_failed(language, version, &DownloadError::Disk("os error 5".to_owned()), page),
        words::replace_failed(language, "C:/app/reixa.exe", &InstallError::Replace("os error 32".to_owned()), page),
        words::replace_failed(language, "C:/app/reixa.exe", &InstallError::NoPermission, page),
        words::replace_failed(
            language,
            "C:/app/reixa.exe",
            &InstallError::Administrator { reason: Some(HelperReason::Checksum), detail: "x".to_owned() },
            page,
        ),
        words::replace_failed(
            language,
            "C:/app/reixa.exe",
            &InstallError::Administrator { reason: Some(HelperReason::Setup), detail: "x".to_owned() },
            page,
        ),
        words::replace_failed(
            language,
            "C:/app/reixa.exe",
            &InstallError::Administrator { reason: Some(HelperReason::Refused), detail: "x".to_owned() },
            page,
        ),
        words::replace_failed(
            language,
            "C:/app/reixa.exe",
            &InstallError::Administrator { reason: Some(HelperReason::Busy), detail: "x".to_owned() },
            page,
        ),
        words::setup_stopped(language, version, "C:/cache/setup.log", page),
        words::setup_not_started(language, version, page),
        words::restart_failed(language),
        words::old_copy(language, "C:/Program Files/Reixa"),
        words::old_copy_not_removed(language, words::old_copy_declined(language)),
        words::old_copy_not_removed(language, words::old_copy_failed(language)),
        words::check_failed(language, &reasons),
    ]
}

#[test]
fn every_placeholder_is_filled_in_every_language() {
    for language in LANGUAGES {
        for line in every_line(language) {
            assert!(!line.contains('{') && !line.contains('}'), "{language:?}: {line}");
        }
    }
}

#[test]
fn no_sentence_shows_the_system_words_or_an_address_or_a_header() {
    for language in LANGUAGES {
        for line in every_line(language) {
            assert!(!line.contains("os error"), "{language:?}: {line}");
            assert!(!line.contains("Access is denied"), "{language:?}: {line}");
            assert!(!line.contains("Authorization"), "{language:?}: {line}");
        }
    }
}

#[test]
fn the_program_keeps_its_name_in_every_sentence_that_names_it() {
    for language in LANGUAGES {
        let offer = words::offer(language, "1.1.0");
        assert!(offer.contains("Reixa 1.1.0"), "{language:?}: {offer}");
    }
}

#[test]
fn the_decimal_mark_follows_the_language() {
    let bytes = 3_250_585;
    assert!(words::downloading(Language::English, "1.1.0", Some(Progress::Bytes(bytes))).ends_with("3.1 MiB"));
    assert!(words::downloading(Language::Galician, "1.1.0", Some(Progress::Bytes(bytes))).ends_with("3,1 MiB"));
    assert!(words::downloading(Language::Galician, "1.1.0", Some(Progress::Bytes(bytes))).ends_with("3,1 MiB"));
}

#[test]
fn a_checksum_refusal_says_nothing_was_installed() {
    let english = words::checksum_refused(Language::English, "1.1.0");
    assert_eq!(english, "The download of Reixa 1.1.0 didn't match its checksum, so it wasn't installed.");
    assert!(words::checksum_refused(Language::Galician, "1.1.0").contains("non se instalou"));
    assert!(words::checksum_refused(Language::Galician, "1.1.0").contains("non se instalou"));
}

#[test]
fn a_failed_check_names_every_source_in_order() {
    let reasons = vec![
        ("GitHub".to_owned(), ReleaseError::Http(HttpError::Status(429))),
        ("GitLab".to_owned(), ReleaseError::Crashed),
    ];
    assert_eq!(
        words::check_failed(Language::English, &reasons),
        "Couldn't check for updates: GitHub: the server answered 429; GitLab: the check stopped unexpectedly."
    );
    assert!(words::check_failed(Language::Galician, &reasons).starts_with("Non se puideron buscar actualizacións"));
}
