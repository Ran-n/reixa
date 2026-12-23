/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:40:45.879937
+ Revised: 	2026/12/23 21:48:24.026789
*/

//! The local forge the rig serves: its releases, signed with the test key, and what each `Serve` answers.

use reixa_test_forge::{Reply, TestForge};
use reixa_update::signature::SecretKey;
use reixa_update::signature::hashes::{checksum_line, digest};
use reixa_update::signature::minisign::{sign, statement};
use reixa_update::{Form, Target, asset_name, checksum_name, signature_name};
use semver::Version;

use super::PAGE;

const BINARY_PATH: &str = "/dl/bin";
const CHECKSUM_PATH: &str = "/dl/b3";
const SIGNATURE_PATH: &str = "/dl/sig";

/// What the local forge answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Serve {
    /// version 1.1.0 with every file: newer than the running 1.0.0
    Newer,
    /// version 1.0.0: the running version
    Same,
    /// 1.1.0 without its program file
    NoBinary,
    /// 1.1.0 whose checksum file names other bytes
    WrongChecksum,
    /// GitHub has 1.1.0, GitLab doesn't answer
    OneForgeDown,
    /// neither forge answers
    BothDown,
}

/// The program's bytes: long enough to stream in chunks.
pub fn program() -> Vec<u8> {
    (0..300_000u32).map(|n| (n % 251) as u8).collect()
}

/// The statement's minisign signature over `bytes`, as the release workflow writes it.
pub fn signature_for(key: &SecretKey, bytes: &[u8], version: &str) -> String {
    let digests = digest(bytes);
    let name = asset_name(&Version::parse(version).expect("a version"), Target::WindowsX86_64, Form::Portable);
    let comment = statement(&Version::parse(version).expect("a version"), &name, &digests.blake3_hex());
    sign(key, &digests.blake2b, &comment).expect("a signature")
}

/// The forge's routes for `serve`, with the signed program.
pub(super) fn forge_serving(serve: Serve, key: &SecretKey) -> TestForge {
    let forge = TestForge::start();
    let bytes = program();
    let name = asset_name(&Version::new(1, 1, 0), Target::WindowsX86_64, Form::Portable);
    forge.route(BINARY_PATH, Reply::ok(bytes.clone()));
    let wrong = if serve == Serve::WrongChecksum { digest(b"other bytes") } else { digest(&bytes) };
    forge.route(CHECKSUM_PATH, Reply::ok(checksum_line(&wrong, &name)));
    forge.route(SIGNATURE_PATH, Reply::ok(signature_for(key, &bytes, "1.1.0")));
    let version = if serve == Serve::Same { "1.0.0" } else { "1.1.0" };
    let assets = assets(&forge, &name, serve);
    let github = match serve {
        Serve::BothDown => Reply::status(503),
        Serve::Newer | Serve::Same | Serve::NoBinary | Serve::WrongChecksum | Serve::OneForgeDown => {
            Reply::ok(github_json(version, &assets))
        }
    };
    forge.route("/github", github);
    let gitlab = match serve {
        Serve::Newer | Serve::Same | Serve::NoBinary | Serve::WrongChecksum => Reply::ok(gitlab_json(version, &assets)),
        Serve::OneForgeDown | Serve::BothDown => Reply::status(404),
    };
    forge.route("/gitlab", gitlab);
    forge.route("/page", Reply::ok("page"));
    forge
}

/// The release's assets: name and address, each file the release has.
fn assets(forge: &TestForge, name: &str, serve: Serve) -> Vec<(String, String)> {
    let mut assets =
        vec![(checksum_name(name), forge.url(CHECKSUM_PATH)), (signature_name(name), forge.url(SIGNATURE_PATH))];
    if serve != Serve::NoBinary {
        assets.insert(0, (name.to_owned(), forge.url(BINARY_PATH)));
    }
    assets
}

fn github_json(version: &str, assets: &[(String, String)]) -> String {
    let listed: Vec<String> =
        assets.iter().map(|(name, url)| format!(r#"{{"name":"{name}","browser_download_url":"{url}"}}"#)).collect();
    format!(r#"{{"tag_name":"v{version}","html_url":"{PAGE}","assets":[{}]}}"#, listed.join(","))
}

fn gitlab_json(version: &str, assets: &[(String, String)]) -> String {
    let listed: Vec<String> =
        assets.iter().map(|(name, url)| format!(r#"{{"name":"{name}","direct_asset_url":"{url}"}}"#)).collect();
    format!(r#"{{"tag_name":"v{version}","_links":{{"self":"{PAGE}"}},"assets":{{"links":[{}]}}}}"#, listed.join(","))
}
