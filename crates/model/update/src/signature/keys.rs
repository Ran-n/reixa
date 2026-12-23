/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.910585
+ Revised: 	2026/12/23 21:48:04.403563
*/

//! Release keys: the public keys built into the app and the secret key only the signing tool holds.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{SigningKey, VerifyingKey};

use super::{KeyError, from_hex, to_hex};
use crate::debug;

/// The public release keys (hex), signing key first, backup second. A signature by either counts.
pub const RELEASE_KEYS: [&str; 2] = [
    // Signing key: RWSy2IE8AtkI46qPhjac6T9bWLKPGiWhPB+z3GLOOOeTdmXXqIcoh7Jd
    "aa8f86369ce93f5b58b28f1a25a13c1fb3dc62ce38e7937665d7a8872887b25d",
    // Backup key: RWSWM5sS1RaurYJh51KY6eNWa/ztkSMBuPh175ykJ63GNoVPnE2vPywO
    "8261e75298e9e3566bfced912301b8f875ef9ca427adc636854f9c4daf3f2c0e",
];

/// The 8-byte ID minisign puts in front of keys and signatures: the start of the key's BLAKE3 hash.
pub type KeyId = [u8; 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKey {
    bytes: [u8; 32],
}

impl PublicKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Result<Self, KeyError> {
        VerifyingKey::from_bytes(&bytes).map_err(|_| KeyError::NotAKey)?;
        Ok(Self { bytes })
    }

    pub fn from_hex(text: &str) -> Result<Self, KeyError> {
        let bytes = from_hex(text.trim()).ok_or(KeyError::NotHex)?;
        Self::from_bytes(bytes.try_into().map_err(|_| KeyError::WrongLength)?)
    }

    /// minisign's form: base64 of `"Ed"` + key ID + key.
    pub fn from_minisign(text: &str) -> Result<Self, KeyError> {
        let raw = STANDARD.decode(text.trim()).map_err(|_| KeyError::NotBase64)?;
        let (algorithm, rest) = raw.split_at_checked(2).ok_or(KeyError::WrongLength)?;
        if algorithm != b"Ed" {
            return Err(KeyError::WrongAlgorithm);
        }
        let (id, key) = rest.split_at_checked(8).ok_or(KeyError::WrongLength)?;
        let key = Self::from_bytes(key.try_into().map_err(|_| KeyError::WrongLength)?)?;
        if id != key.id() {
            return Err(KeyError::IdMismatch);
        }
        Ok(key)
    }

    /// A key in either form: minisign's (starts `RW`) or 64 hex characters.
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        let text = text.trim();
        if text.len() == 64 { Self::from_hex(text) } else { Self::from_minisign(text) }
    }

    pub fn id(&self) -> KeyId {
        blake3::hash(&self.bytes).as_bytes()[..8].try_into().expect("8 of 32 bytes")
    }

    pub fn to_hex(&self) -> String {
        to_hex(&self.bytes)
    }

    pub fn to_minisign(&self) -> String {
        let mut raw = Vec::with_capacity(42);
        raw.extend_from_slice(b"Ed");
        raw.extend_from_slice(&self.id());
        raw.extend_from_slice(&self.bytes);
        STANDARD.encode(raw)
    }

    pub(super) fn verifying(&self) -> VerifyingKey {
        VerifyingKey::from_bytes(&self.bytes).expect("checked when made")
    }
}

/// A signing key: 32 random bytes, kept as one line of hex. Wiped from memory when dropped.
pub struct SecretKey {
    key: SigningKey,
}

impl SecretKey {
    pub fn generate() -> Result<Self, KeyError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| KeyError::NoRandomness)?;
        let key = SigningKey::from_bytes(&bytes);
        bytes.fill(0);
        Ok(Self { key })
    }

    /// One line of hex; whitespace around it (a piped newline) is ignored.
    pub fn from_hex(text: &str) -> Result<Self, KeyError> {
        let mut bytes: [u8; 32] =
            from_hex(text.trim()).ok_or(KeyError::NotHex)?.try_into().map_err(|_| KeyError::WrongLength)?;
        let key = SigningKey::from_bytes(&bytes);
        bytes.fill(0);
        Ok(Self { key })
    }

    pub fn to_hex(&self) -> String {
        to_hex(self.key.as_bytes())
    }

    pub fn public(&self) -> PublicKey {
        PublicKey { bytes: self.key.verifying_key().to_bytes() }
    }

    pub(super) fn signing(&self) -> &SigningKey {
        &self.key
    }
}

/// The built-in keys, signing key first. A malformed one is a programming error: the test
/// `every_built_in_key_parses` catches it before release, and here it is logged and not trusted.
pub fn built_in_keys() -> Vec<PublicKey> {
    RELEASE_KEYS
        .iter()
        .filter_map(|hex| {
            PublicKey::from_hex(hex)
                .inspect_err(|error| {
                    tracing::error!(target: "reixa::update", %error, "a built-in release key is malformed and isn't trusted");
                })
                .ok()
        })
        .collect()
}

/// The keys this program trusts: the built-in ones, or in a debug build the `REIXA_UPDATE_KEY` test key.
pub fn trusted_keys() -> Vec<PublicKey> {
    match debug::value(debug::KEY_VAR) {
        Some(text) => PublicKey::parse(&text).map(|key| vec![key]).unwrap_or_else(|error| {
            tracing::warn!(target: "reixa::update", %error, "the test key override isn't a key; trusting none");
            Vec::new()
        }),
        None => built_in_keys(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_keys_are_valid_and_distinct() {
        let keys = built_in_keys();
        assert_eq!(keys.len(), RELEASE_KEYS.len());
        assert_ne!(keys[0], keys[1]);
        assert_ne!(keys[0].id(), keys[1].id());
    }

    #[test]
    fn every_built_in_key_parses() {
        for hex in RELEASE_KEYS {
            assert!(PublicKey::from_hex(hex).is_ok(), "built-in key {hex} doesn't parse");
        }
    }

    #[test]
    fn a_key_round_trips_through_both_forms() {
        let key = SecretKey::generate().unwrap().public();
        let minisign = key.to_minisign();
        assert!(minisign.starts_with("RW") && minisign.len() == 56);
        assert_eq!(PublicKey::parse(&minisign), Ok(key));
        assert_eq!(PublicKey::parse(&key.to_hex()), Ok(key));
    }

    #[test]
    fn malformed_keys_are_named() {
        let good = SecretKey::generate().unwrap().public().to_minisign();
        let mut raw = STANDARD.decode(&good).unwrap();
        raw[2] ^= 1;
        assert_eq!(PublicKey::parse(&STANDARD.encode(&raw)), Err(KeyError::IdMismatch));
        raw[0] = b'X';
        assert_eq!(PublicKey::parse(&STANDARD.encode(&raw)), Err(KeyError::WrongAlgorithm));
        assert_eq!(PublicKey::parse(""), Err(KeyError::WrongLength));
        assert_eq!(PublicKey::parse("!!!"), Err(KeyError::NotBase64));
        assert_eq!(PublicKey::parse(&"zz".repeat(32)), Err(KeyError::NotHex));
        assert_eq!(PublicKey::from_hex("abcd"), Err(KeyError::WrongLength));
        assert_eq!(SecretKey::from_hex("+1").err(), Some(KeyError::NotHex));
    }

    #[test]
    fn a_secret_key_ignores_surrounding_whitespace() {
        let key = SecretKey::generate().unwrap();
        let again = SecretKey::from_hex(&format!("  {}\r\n\t", key.to_hex())).unwrap();
        assert_eq!(again.public(), key.public());
    }
}
