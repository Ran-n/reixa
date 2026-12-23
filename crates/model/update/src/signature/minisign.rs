/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.997191
+ Revised: 	2026/12/23 21:48:04.330512
*/

//! minisign's signature format, prehashed mode only, so anyone can check a download with
//! `minisign -Vm <file> -P <key>`.
//!
//! ```text
//! untrusted comment: signature from reixa-sign
//! base64("ED" + key ID + Ed25519 signature over the file's BLAKE2b-512 hash)
//! trusted comment: reixa-release-v2 version:<v> file:<name> blake3:<hex>
//! base64(Ed25519 signature over (first signature + trusted comment text))
//! ```

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer};
use semver::Version;

use super::SignatureError;
use super::keys::{KeyId, PublicKey, SecretKey};

pub const UNTRUSTED_COMMENT: &str = "untrusted comment: signature from reixa-sign";
const TRUSTED_PREFIX: &str = "trusted comment: ";
const UNTRUSTED_PREFIX: &str = "untrusted comment: ";

/// The release statement: signing the version and name as well as the hash means a genuine
/// older build, or another target's, can't be served as the offered one.
pub fn statement(version: &Version, file_name: &str, blake3_hex: &str) -> String {
    format!("reixa-release-v2 version:{version} file:{file_name} blake3:{}", blake3_hex.to_ascii_lowercase())
}

/// A parsed `.minisig` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinisignSignature {
    pub key_id: KeyId,
    pub file_signature: [u8; 64],
    pub trusted_comment: String,
    pub global_signature: [u8; 64],
}

fn unreadable(why: &str) -> SignatureError {
    SignatureError::Unreadable(why.to_owned())
}

fn decode_line(line: &str) -> Result<Vec<u8>, SignatureError> {
    STANDARD.decode(line.trim_end()).map_err(|_| unreadable("a signature line isn't base64"))
}

/// Reads the four lines; `\n` or `\r\n`; the untrusted comment's text is ignored.
pub fn parse(text: &str) -> Result<MinisignSignature, SignatureError> {
    let mut lines = text.lines().map(|line| line.strip_suffix('\r').unwrap_or(line));
    let mut next = |what: &str| lines.next().ok_or_else(|| unreadable(&format!("the {what} line is missing")));
    if !next("untrusted comment")?.starts_with(UNTRUSTED_PREFIX) {
        return Err(unreadable("it doesn't start with an untrusted comment"));
    }
    let first = decode_line(next("signature")?)?;
    let (algorithm, rest) = first.split_at_checked(2).ok_or_else(|| unreadable("the signature is too short"))?;
    match algorithm {
        b"ED" => {}
        b"Ed" => return Err(unreadable("it is in minisign's legacy mode, which isn't accepted")),
        _ => return Err(unreadable("the signature algorithm is unknown")),
    }
    if rest.len() != 72 {
        return Err(unreadable("the signature has the wrong length"));
    }
    let trusted_comment = next("trusted comment")?
        .strip_prefix(TRUSTED_PREFIX)
        .ok_or_else(|| unreadable("the trusted comment line is missing its prefix"))?
        .to_owned();
    let global: [u8; 64] = decode_line(next("global signature")?)?
        .try_into()
        .map_err(|_| unreadable("the global signature has the wrong length"))?;
    Ok(MinisignSignature {
        key_id: rest[..8].try_into().expect("8 bytes"),
        file_signature: rest[8..].try_into().expect("64 bytes"),
        trusted_comment,
        global_signature: global,
    })
}

/// The four-line text for a file's BLAKE2b-512 hash and a one-line trusted comment.
pub fn sign(key: &SecretKey, blake2b: &[u8; 64], trusted_comment: &str) -> Result<String, SignatureError> {
    if trusted_comment.contains(['\n', '\r']) {
        return Err(SignatureError::CommentHasLineBreak);
    }
    let file_signature = key.signing().sign(blake2b).to_bytes();
    let mut global_message = file_signature.to_vec();
    global_message.extend_from_slice(trusted_comment.as_bytes());
    let global = key.signing().sign(&global_message).to_bytes();
    let mut first = Vec::with_capacity(74);
    first.extend_from_slice(b"ED");
    first.extend_from_slice(&key.public().id());
    first.extend_from_slice(&file_signature);
    Ok(format!(
        "{UNTRUSTED_COMMENT}\n{}\n{TRUSTED_PREFIX}{trusted_comment}\n{}\n",
        STANDARD.encode(first),
        STANDARD.encode(global)
    ))
}

/// The fields of a release statement, read back from a trusted comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub version: Version,
    pub file: String,
    /// BLAKE3 hash, lowercase hex.
    pub blake3: String,
}

/// Reads a trusted comment as a statement. Strict: the text must be exactly what [`statement`]
/// writes for the fields it found, so a lenient parse can't accept a near-miss.
pub fn read_statement(comment: &str) -> Option<Statement> {
    let rest = comment.strip_prefix("reixa-release-v2 version:")?;
    let (version, rest) = rest.split_once(" file:")?;
    let (file, blake3) = rest.split_once(" blake3:")?;
    let found = Statement { version: Version::parse(version).ok()?, file: file.to_owned(), blake3: blake3.to_owned() };
    (statement(&found.version, &found.file, &found.blake3) == comment).then_some(found)
}

/// The trusted key whose ID matches and whose global signature holds for the comment.
fn signing_key<'a>(signature: &MinisignSignature, keys: &'a [PublicKey]) -> Result<&'a PublicKey, SignatureError> {
    let mut message = signature.file_signature.to_vec();
    message.extend_from_slice(signature.trusted_comment.as_bytes());
    let global = Signature::from_bytes(&signature.global_signature);
    keys.iter()
        .find(|key| key.id() == signature.key_id && key.verifying().verify_strict(&message, &global).is_ok())
        .ok_or(SignatureError::NotSigned)
}

/// Before a download: the global signature holds for a trusted key whose ID matches, and the
/// trusted comment is exactly the expected statement. Returns the key that signed it.
pub fn accept_statement(
    signature: &MinisignSignature,
    keys: &[PublicKey],
    expected_comment: &str,
) -> Result<PublicKey, SignatureError> {
    let key = *signing_key(signature, keys)?;
    if signature.trusted_comment != expected_comment {
        return Err(SignatureError::WrongStatement);
    }
    Ok(key)
}

/// For the administrator's copy, which has no expected statement: a trusted key must have signed
/// the comment, and the comment must read as a statement. Returns the key and the statement.
pub fn accept_signed(
    signature: &MinisignSignature,
    keys: &[PublicKey],
) -> Result<(PublicKey, Statement), SignatureError> {
    let key = *signing_key(signature, keys)?;
    let found = read_statement(&signature.trusted_comment).ok_or(SignatureError::WrongStatement)?;
    Ok((key, found))
}

/// After a download: the file signature holds for the BLAKE2b-512 hash of the bytes received.
pub fn accept_file(signature: &MinisignSignature, key: &PublicKey, blake2b: &[u8; 64]) -> Result<(), SignatureError> {
    let file = Signature::from_bytes(&signature.file_signature);
    key.verifying().verify_strict(blake2b, &file).map_err(|_| SignatureError::NotForThisFile)
}

#[cfg(test)]
mod tests;
