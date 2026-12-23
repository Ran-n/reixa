/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.872704
+ Revised: 	2026/12/23 21:48:04.169908
*/

//! BLAKE3 (the published checksum) and BLAKE2b-512 (what minisign signs), computed in one pass.

use std::io::Read;
use std::path::Path;

use blake2::{Blake2b512, Digest};

/// Both hashes of the same bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digests {
    pub blake3: [u8; 32],
    pub blake2b: [u8; 64],
}

impl Digests {
    pub fn blake3_hex(&self) -> String {
        super::to_hex(&self.blake3)
    }
}

/// Feeds both hashes at once.
#[derive(Default)]
pub struct Hasher {
    blake3: blake3::Hasher,
    blake2b: Blake2b512,
}

impl Hasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.blake3.update(bytes);
        self.blake2b.update(bytes);
    }

    pub fn finish(self) -> Digests {
        Digests { blake3: *self.blake3.finalize().as_bytes(), blake2b: self.blake2b.finalize().into() }
    }
}

pub fn digest(bytes: &[u8]) -> Digests {
    let mut hasher = Hasher::new();
    hasher.update(bytes);
    hasher.finish()
}

/// The size of the pieces files are read and streamed in: hashing, the download reader and the
/// download's default `Limits::chunk` all use it.
pub const CHUNK_SIZE: usize = 64 * 1024;

/// Both hashes of a file, read in [`CHUNK_SIZE`] pieces.
pub fn digest_file(path: &Path) -> std::io::Result<Digests> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buffer = vec![0u8; CHUNK_SIZE];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Ok(hasher.finish()),
            Ok(read) => hasher.update(&buffer[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// A BLAKE3 hash written as hex: 32 bytes, two characters each.
const BLAKE3_HEX_LEN: usize = 64;

/// The hash in a `.b3` file: the first 64 characters of its first line, hex in either case,
/// returned in lowercase.
pub fn parse_checksum_line(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    let hash = first.get(..BLAKE3_HEX_LEN)?;
    let ends_cleanly = first[BLAKE3_HEX_LEN..].chars().next().is_none_or(char::is_whitespace);
    (ends_cleanly && hash.chars().all(|c| c.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
}

/// The `b3sum` line written next to an asset.
pub fn checksum_line(digests: &Digests, file_name: &str) -> String {
    format!("{}  {file_name}\n", digests.blake3_hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference vectors: the empty input and "abc" for both hashes.
    #[test]
    fn matches_reference_vectors() {
        let empty = digest(b"");
        assert_eq!(empty.blake3_hex(), "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
        assert_eq!(
            super::super::to_hex(&empty.blake2b),
            "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
        );
        let abc = digest(b"abc");
        assert_eq!(abc.blake3_hex(), "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
        assert_eq!(
            super::super::to_hex(&abc.blake2b),
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
    }

    #[test]
    fn reads_a_b3sum_line_in_either_case() {
        let hash = "AF1349B9F5F9A1A6A0404DEA36DCC9499BCB25C9ADC112B7CC9A93CAE41F3262";
        assert_eq!(parse_checksum_line(&format!("{hash}  file\r\n")), Some(hash.to_ascii_lowercase()));
        assert_eq!(parse_checksum_line(hash), Some(hash.to_ascii_lowercase()));
        assert_eq!(parse_checksum_line(""), None);
        assert_eq!(parse_checksum_line(&hash[..63]), None);
        assert_eq!(parse_checksum_line(&format!("{}g  file", &hash[..63])), None);
        assert_eq!(parse_checksum_line(&format!("{hash}0  file")), None);
    }

    #[test]
    fn a_file_hashes_like_its_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("f");
        let bytes: Vec<u8> = (0..200_000u32).map(|n| n as u8).collect();
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(digest_file(&path).unwrap(), digest(&bytes));
        assert_eq!(checksum_line(&digest(b""), "f"), format!("{}  f\n", digest(b"").blake3_hex()));
    }
}
