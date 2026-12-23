/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.952920
+ Revised: 	2026/12/23 21:48:04.979357
*/

use proptest::prelude::*;

use super::*;
use crate::signature::hashes::digest;

struct Signed {
    key: SecretKey,
    bytes: Vec<u8>,
    comment: String,
    text: String,
}

fn version() -> Version {
    Version::new(1, 2, 3)
}

fn signed(bytes: &[u8]) -> Signed {
    let key = SecretKey::generate().unwrap();
    let digests = digest(bytes);
    let comment = statement(&version(), "reixa-1.2.3-linux-x86_64-portable", &digests.blake3_hex());
    let text = sign(&key, &digests.blake2b, &comment).unwrap();
    Signed { key, bytes: bytes.to_vec(), comment, text }
}

/// Both checks, as the updater runs them.
fn accepts(text: &str, keys: &[PublicKey], comment: &str, bytes: &[u8]) -> Result<(), SignatureError> {
    let signature = parse(text)?;
    let key = accept_statement(&signature, keys, comment)?;
    accept_file(&signature, &key, &digest(bytes).blake2b)
}

#[test]
fn accepts_its_own_comment_file_and_key() {
    let s = signed(b"program");
    assert_eq!(accepts(&s.text, &[s.key.public()], &s.comment, &s.bytes), Ok(()));
}

#[test]
fn refuses_another_version_asset_or_hash() {
    let s = signed(b"program");
    let hash = digest(b"program").blake3_hex();
    for other in [
        statement(&Version::new(1, 2, 4), "reixa-1.2.3-linux-x86_64-portable", &hash),
        statement(&version(), "reixa-1.2.3-windows-x86_64-portable.exe", &hash),
        statement(&version(), "reixa-1.2.3-linux-x86_64-portable", &digest(b"other").blake3_hex()),
    ] {
        assert_eq!(accepts(&s.text, &[s.key.public()], &other, &s.bytes), Err(SignatureError::WrongStatement));
    }
}

#[test]
fn refuses_other_bytes_and_a_strangers_key() {
    let s = signed(b"program");
    assert_eq!(accepts(&s.text, &[s.key.public()], &s.comment, b"tampered"), Err(SignatureError::NotForThisFile));
    let stranger = SecretKey::generate().unwrap().public();
    assert_eq!(accepts(&s.text, &[stranger], &s.comment, &s.bytes), Err(SignatureError::NotSigned));
}

#[test]
fn hash_case_doesnt_matter() {
    let hash = digest(b"x").blake3_hex();
    assert_eq!(statement(&version(), "f", &hash.to_ascii_uppercase()), statement(&version(), "f", &hash));
}

#[test]
fn either_trusted_key_is_enough_and_a_rotated_out_key_stops_counting() {
    let s = signed(b"program");
    let other = SecretKey::generate().unwrap().public();
    assert_eq!(accepts(&s.text, &[other, s.key.public()], &s.comment, &s.bytes), Ok(()));
    assert_eq!(accepts(&s.text, &[s.key.public(), other], &s.comment, &s.bytes), Ok(()));
    assert_eq!(accepts(&s.text, &[other], &s.comment, &s.bytes), Err(SignatureError::NotSigned));
}

#[test]
fn the_untrusted_comment_and_crlf_change_nothing() {
    let s = signed(b"program");
    let changed = s.text.replacen("signature from reixa-sign", "anything at all", 1).replace('\n', "\r\n");
    assert_eq!(accepts(&changed, &[s.key.public()], &s.comment, &s.bytes), Ok(()));
}

#[test]
fn parts_of_two_genuine_files_cant_be_mixed() {
    let a = signed(b"first");
    let digests = digest(b"second");
    let comment_b = statement(&version(), "reixa-1.2.3-linux-x86_64-portable", &digests.blake3_hex());
    let b_text = sign(&a.key, &digests.blake2b, &comment_b).unwrap();
    let (a_lines, b_lines): (Vec<&str>, Vec<&str>) = (a.text.lines().collect(), b_text.lines().collect());
    // A's file signature with B's comment and global signature: the global signature no longer holds.
    let mixed = format!("{}\n{}\n{}\n{}\n", a_lines[0], a_lines[1], b_lines[2], b_lines[3]);
    assert_eq!(accepts(&mixed, &[a.key.public()], &comment_b, b"first"), Err(SignatureError::NotSigned));
}

#[test]
fn a_changed_key_id_is_refused() {
    let s = signed(b"program");
    let mut signature = parse(&s.text).unwrap();
    signature.key_id[0] ^= 1;
    assert_eq!(accept_statement(&signature, &[s.key.public()], &s.comment), Err(SignatureError::NotSigned));
}

#[test]
fn signing_refuses_a_multi_line_comment() {
    let key = SecretKey::generate().unwrap();
    assert_eq!(sign(&key, &[0; 64], "a\nb"), Err(SignatureError::CommentHasLineBreak));
    assert_eq!(sign(&key, &[0; 64], "a\rb"), Err(SignatureError::CommentHasLineBreak));
}

#[test]
fn malformed_signatures_are_named() {
    let s = signed(b"program");
    let lines: Vec<&str> = s.text.lines().collect();
    let legacy = {
        let mut raw = STANDARD.decode(lines[1]).unwrap();
        raw[1] = b'd';
        STANDARD.encode(raw)
    };
    let cases = [
        String::new(),
        lines[0].to_owned(),
        format!("{}\n{}", lines[0], lines[1]),
        format!("{}\n{}\n{}", lines[0], lines[1], lines[2]),
        format!("comment\n{}\n{}\n{}", lines[1], lines[2], lines[3]),
        format!("{}\n!!!\n{}\n{}", lines[0], lines[2], lines[3]),
        format!("{}\n{}\n{}\n{}", lines[0], STANDARD.encode([b'E', b'D', 1, 2]), lines[2], lines[3]),
        format!("{}\n{legacy}\n{}\n{}", lines[0], lines[2], lines[3]),
        format!("{}\n{}\nno prefix\n{}", lines[0], lines[1], lines[3]),
        format!("{}\n{}\n{}\n{}", lines[0], lines[1], lines[2], STANDARD.encode([0u8; 10])),
        // The older hex `.sig` format.
        format!("{}\n", "ab".repeat(64)),
    ];
    for case in cases {
        assert!(matches!(parse(&case), Err(SignatureError::Unreadable(_))), "{case:?}");
    }
    assert!(
        matches!(parse(&format!("{}\n{legacy}\n{}\n{}", lines[0], lines[2], lines[3])), Err(SignatureError::Unreadable(why)) if why.contains("legacy"))
    );
}

/// minisign-verify is an independent implementation of the format; it must accept what we write.
#[test]
fn an_independent_minisign_verifier_accepts_what_we_write() {
    let s = signed(b"an independent check");
    let public = minisign_verify::PublicKey::from_base64(&s.key.public().to_minisign()).unwrap();
    let signature = minisign_verify::Signature::decode(&s.text).unwrap();
    assert_eq!(signature.trusted_comment(), s.comment);
    public.verify(&s.bytes, &signature, false).unwrap();
    assert!(public.verify(b"other bytes", &signature, false).is_err());
}

proptest! {
    /// Changing any character of the signature text fails a check (or changes nothing the
    /// checks read, such as the untrusted comment's text).
    #[test]
    fn changing_any_part_fails(at in 0usize..400, byte in any::<u8>()) {
        let s = signed(b"program");
        let mut text = s.text.clone().into_bytes();
        let at = at % text.len();
        let untrusted_end = UNTRUSTED_COMMENT.len();
        prop_assume!(at >= untrusted_end && text[at] != byte && text[at] != b'\n');
        text[at] = byte;
        if let Ok(text) = String::from_utf8(text) {
            prop_assert!(accepts(&text, &[s.key.public()], &s.comment, &s.bytes).is_err());
        }
    }
}
