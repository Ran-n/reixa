/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.760541
+ Revised: 	2026/12/23 21:48:03.605156
*/

use super::*;

const GITHUB: &[u8] = include_bytes!("../../tests/fixtures/github_latest.json");
const GITLAB: &[u8] = include_bytes!("../../tests/fixtures/gitlab_latest.json");

#[test]
fn reads_a_real_github_answer() {
    let release = parse_github(GITHUB).unwrap();
    assert_eq!(release.version, Version::new(15, 2, 0));
    assert_eq!(release.page, "https://github.com/BurntSushi/ripgrep/releases/tag/15.2.0");
    assert_eq!(release.assets.len(), 28);
    let asset = release.asset("ripgrep-15.2.0-aarch64-apple-darwin.tar.gz").unwrap();
    assert!(asset.url.starts_with("https://github.com/BurntSushi/ripgrep/releases/download/15.2.0/"));
}

#[test]
fn reads_a_real_gitlab_answer_preferring_the_direct_url() {
    let release = parse_gitlab(GITLAB).unwrap();
    assert_eq!(release.version, Version::new(1, 131, 0));
    assert_eq!(release.page, "https://gitlab.com/gitlab-org/cli/-/releases/v1.131.0");
    assert_eq!(release.assets.len(), 36);
    let asset = release.asset("glab_1.131.0_linux_amd64.tar.gz").unwrap();
    assert_eq!(
        asset.url,
        "https://gitlab.com/gitlab-org/cli/-/releases/v1.131.0/downloads/glab_1.131.0_linux_amd64.tar.gz"
    );
}

#[test]
fn gitlab_falls_back_to_the_plain_url() {
    let json = br#"{"tag_name":"v2.0.0","_links":{"self":"p"},"assets":{"links":[{"name":"a","url":"u"}]}}"#;
    assert_eq!(parse_gitlab(json).unwrap().assets, vec![Asset { name: "a".to_owned(), url: "u".to_owned() }]);
}

#[test]
fn tags_with_or_without_v() {
    assert_eq!(parse_tag("v1.2.3").unwrap(), Version::new(1, 2, 3));
    assert_eq!(parse_tag("1.2.3").unwrap(), Version::new(1, 2, 3));
    assert_eq!(parse_tag("1.2.3-rc.1").unwrap().pre.as_str(), "rc.1");
    for bad in ["", "v", "latest", "1.2", "vv1.2.3", " 1.2.3"] {
        assert_eq!(parse_tag(bad), Err(ReleaseError::BadTag(bad.to_owned())), "{bad:?}");
    }
}

#[test]
fn missing_fields_are_named() {
    assert_eq!(parse_github(br#"{"html_url":"p","assets":[]}"#), Err(ReleaseError::MissingField("tag_name")));
    assert_eq!(parse_github(br#"{"tag_name":"1.0.0","assets":[]}"#), Err(ReleaseError::MissingField("html_url")));
    assert_eq!(parse_github(br#"{"tag_name":"1.0.0","html_url":"p"}"#), Err(ReleaseError::MissingField("assets")));
    assert_eq!(
        parse_gitlab(br#"{"tag_name":"1.0.0","assets":{"links":[]}}"#),
        Err(ReleaseError::MissingField("_links.self"))
    );
    assert_eq!(
        parse_gitlab(br#"{"tag_name":"1.0.0","_links":{"self":"p"},"assets":{}}"#),
        Err(ReleaseError::MissingField("assets.links"))
    );
}

#[test]
fn a_malformed_asset_is_skipped_and_the_rest_kept() {
    let github =
        br#"{"tag_name":"1.0.0","html_url":"p","assets":[{"name":"a"},{"name":"b","browser_download_url":"u"}]}"#;
    let release = parse_github(github).unwrap();
    assert_eq!(release.assets, vec![Asset { name: "b".to_owned(), url: "u".to_owned() }]);
    let gitlab =
        br#"{"tag_name":"1.0.0","_links":{"self":"p"},"assets":{"links":[{"name":"a"},{"name":"b","url":"u"}]}}"#;
    let release = parse_gitlab(gitlab).unwrap();
    assert_eq!(release.assets, vec![Asset { name: "b".to_owned(), url: "u".to_owned() }]);
}

#[test]
fn garbage_is_unparsable() {
    assert_eq!(parse_github(b"<html>"), Err(ReleaseError::Unparsable));
    assert_eq!(parse_gitlab(b""), Err(ReleaseError::Unparsable));
}
