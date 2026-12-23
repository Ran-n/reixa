/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.507234
+ Revised: 	2026/12/23 21:47:58.336815
*/

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use reixa_network::{HttpOptions, UreqHttp};
use reixa_test_forge::{Reply, TestForge};
use semver::Version;

use super::*;
use crate::release::{Asset, Release};
use crate::signature::SecretKey;
use crate::signature::hashes::{checksum_line, digest};
use crate::signature::minisign::sign;

pub(super) const NAME: &str = "reixa-1.1.0-windows-x86_64-portable.exe";
pub(super) const BIN: &str = "/dl/bin";

/// A forge serving one signed program, its folder and the tools to tweak it.
pub(super) struct Fixture {
    pub(super) forge: TestForge,
    pub(super) key: SecretKey,
    pub(super) offer: Offer,
    pub(super) folder: tempfile::TempDir,
    pub(super) http: Arc<dyn HttpClient>,
}

pub(super) fn program() -> Vec<u8> {
    (0..300_000u32).map(|n| (n % 251) as u8).collect()
}

pub(super) fn signature_for(key: &SecretKey, bytes: &[u8], version: &str, name: &str) -> String {
    let digests = digest(bytes);
    let comment = statement(&Version::parse(version).unwrap(), name, &digests.blake3_hex());
    sign(key, &digests.blake2b, &comment).unwrap()
}

pub(super) fn fixture() -> Fixture {
    let forge = TestForge::start();
    let key = SecretKey::generate().unwrap();
    let bytes = program();
    forge.route(BIN, Reply::ok(bytes.clone()));
    forge.route("/dl/b3", Reply::ok(checksum_line(&digest(&bytes), NAME)));
    forge.route("/dl/sig", Reply::ok(signature_for(&key, &bytes, "1.1.0", NAME)));
    let asset = |name: &str, path: &str| Asset { name: name.to_owned(), url: forge.url(path) };
    let offer = Offer {
        release: Release { version: Version::new(1, 1, 0), page: forge.url("/page"), assets: Vec::new() },
        binary: asset(NAME, BIN),
        checksum: asset(&format!("{NAME}.b3"), "/dl/b3"),
        signature: asset(&format!("{NAME}.minisig"), "/dl/sig"),
    };
    let options = HttpOptions {
        user_agent: "reixa/test".to_owned(),
        connect_timeout: Duration::from_secs(5),
        total_timeout: Some(Duration::from_secs(30)),
        https_only: false,
    };
    let http = Arc::new(UreqHttp::new(&options));
    Fixture { forge, key, offer, folder: tempfile::tempdir().unwrap(), http }
}

impl Fixture {
    pub(super) fn run(&self, limits: Limits, cancel: &AtomicBool) -> Result<VerifiedFile, DownloadError> {
        let mut steps = Vec::new();
        let keys = [self.key.public()];
        let job = DownloadJob { http: &*self.http, offer: &self.offer, keys: &keys, folder: self.folder.path() };
        download(job, Watch { limits, cancel }, &mut |step| steps.push(step))
    }

    pub(super) fn files_left(&self) -> usize {
        std::fs::read_dir(self.folder.path()).map(|entries| entries.count()).unwrap_or(0)
    }
}

#[test]
fn a_good_download_verifies() {
    let f = fixture();
    let file = f.run(Limits::default(), &AtomicBool::new(false)).unwrap();
    assert_eq!(std::fs::read(file.path()).unwrap(), program());
    assert!(file.path().file_name().unwrap().to_string_lossy().starts_with(DOWNLOAD_PREFIX_FOR_TESTS));
    drop(file);
    assert_eq!(f.files_left(), 0, "an uninstalled download is deleted");
}

pub(super) const DOWNLOAD_PREFIX_FOR_TESTS: &str = crate::install::DOWNLOAD_PREFIX;

#[test]
fn progress_comes_once_per_percent() {
    let f = fixture();
    let mut steps = Vec::new();
    let keys = [f.key.public()];
    let job = DownloadJob { http: &*f.http, offer: &f.offer, keys: &keys, folder: f.folder.path() };
    let watch = Watch { limits: Limits::default(), cancel: &AtomicBool::new(false) };
    let _file = download(job, watch, &mut |s| steps.push(s)).unwrap();
    assert_eq!(steps.last(), Some(&Progress::Percent(100)));
    let mut sorted = steps.clone();
    sorted.dedup();
    assert_eq!(sorted.len(), steps.len());
}

mod proof;
mod transfer;
