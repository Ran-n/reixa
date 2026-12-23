/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.423523
+ Revised: 	2026/12/23 21:47:58.492162
*/

use super::*;

/// Refused before the program is requested at all.
fn refused_early(f: &Fixture, expected: impl Fn(&DownloadError) -> bool) {
    let result = f.run(Limits::default(), &AtomicBool::new(false));
    assert!(matches!(&result, Err(error) if expected(error)), "{:?}", result.err());
    assert_eq!(f.forge.hits(BIN), 0, "the program must not be requested");
    assert_eq!(f.files_left(), 0);
}

#[test]
fn a_malformed_checksum_is_refused_before_the_download() {
    let f = fixture();
    f.forge.route("/dl/b3", Reply::ok("not a hash"));
    refused_early(&f, |e| *e == DownloadError::BadChecksumFile);
}

#[test]
fn a_strangers_signature_is_refused_before_the_download() {
    let f = fixture();
    let stranger = SecretKey::generate().unwrap();
    f.forge.route("/dl/sig", Reply::ok(signature_for(&stranger, &program(), "1.1.0", NAME)));
    refused_early(&f, |e| *e == DownloadError::Signature(SignatureError::NotSigned));
}

#[test]
fn a_genuine_signature_for_other_bytes_or_version_is_refused_before_the_download() {
    let f = fixture();
    f.forge.route("/dl/sig", Reply::ok(signature_for(&f.key, b"another program", "1.1.0", NAME)));
    refused_early(&f, |e| *e == DownloadError::Signature(SignatureError::WrongStatement));
    f.forge.route("/dl/sig", Reply::ok(signature_for(&f.key, &program(), "1.0.0", NAME)));
    refused_early(&f, |e| *e == DownloadError::Signature(SignatureError::WrongStatement));
}

#[test]
fn a_missing_or_older_format_signature_is_refused_before_the_download() {
    let f = fixture();
    f.forge.route("/dl/sig", Reply::status(404));
    refused_early(&f, |e| *e == DownloadError::Http(HttpError::Status(404)));
    f.forge.route("/dl/sig", Reply::ok("ab".repeat(64)));
    refused_early(&f, |e| matches!(e, DownloadError::Signature(SignatureError::Unreadable(_))));
}

#[test]
fn a_right_comment_over_a_file_signature_for_other_bytes_is_refused_after_the_download() {
    let f = fixture();
    // The statement names the real program's hash, but the first signature covers other bytes.
    let real = digest(&program());
    let comment = statement(&Version::new(1, 1, 0), NAME, &real.blake3_hex());
    let other = digest(b"other bytes");
    f.forge.route("/dl/sig", Reply::ok(sign(&f.key, &other.blake2b, &comment).unwrap()));
    assert_eq!(
        f.run(Limits::default(), &AtomicBool::new(false)).err(),
        Some(DownloadError::Signature(SignatureError::NotForThisFile))
    );
    assert_eq!(f.forge.hits(BIN), 1);
    assert_eq!(f.files_left(), 0);
}

#[test]
fn a_checksum_mismatch_deletes_the_file() {
    let f = fixture();
    let mut tampered = program();
    tampered[10] ^= 1;
    f.forge.route(BIN, Reply::ok(tampered));
    assert_eq!(f.run(Limits::default(), &AtomicBool::new(false)).err(), Some(DownloadError::ChecksumMismatch));
    assert_eq!(f.files_left(), 0);
}
