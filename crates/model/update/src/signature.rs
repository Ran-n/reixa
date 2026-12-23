/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.036852
+ Revised: 	2026/12/23 21:48:03.600463
*/

//! Release keys, minisign-format signatures and the hashes they cover.

pub mod hashes;
mod keys;
pub mod minisign;

use thiserror::Error;

pub use keys::{KeyId, PublicKey, RELEASE_KEYS, SecretKey, built_in_keys, trusted_keys};

/// Why a key couldn't be read or made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KeyError {
    #[error("the key isn't hex")]
    NotHex,
    #[error("the key isn't base64")]
    NotBase64,
    #[error("the key has the wrong length")]
    WrongLength,
    #[error("the key isn't an Ed25519 key")]
    WrongAlgorithm,
    #[error("the key's ID doesn't match the key")]
    IdMismatch,
    #[error("the bytes aren't a valid public key")]
    NotAKey,
    #[error("the system gave no randomness for a new key")]
    NoRandomness,
}

/// Why a signature was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SignatureError {
    #[error("the signature isn't readable: {0}")]
    Unreadable(String),
    #[error("no trusted release key signed it")]
    NotSigned,
    #[error("it is signed for another version, file or checksum")]
    WrongStatement,
    #[error("the signature isn't for these bytes")]
    NotForThisFile,
    #[error("a trusted comment must be one line")]
    CommentHasLineBreak,
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn from_hex(text: &str) -> Option<Vec<u8>> {
    // from_str_radix alone would also take a leading `+`.
    if !text.len().is_multiple_of(2) || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}
