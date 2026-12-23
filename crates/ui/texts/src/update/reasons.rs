/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.176634
+ Revised: 	2026/12/23 21:48:19.238300
*/

//! Why something failed, in a short sentence that never shows the system's own words or an address.

use crate::Language;
use reixa_network::HttpError;
use reixa_update::{DownloadError, InstallError, ReleaseError};

use super::administrator::helper_reason;
use super::words::{fill, pick};

/// A byte count in MiB with one decimal, with the language's decimal mark.
pub fn mebibytes(language: Language, bytes: u64) -> String {
    let text = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0));
    match language {
        Language::English => text,
        Language::Galician => text.replace('.', ","),
    }
}

/// Why a source gave no release.
pub fn release_reason(language: Language, error: &ReleaseError) -> String {
    match error {
        ReleaseError::Http(error) => http_reason(language, error),
        ReleaseError::Unparsable | ReleaseError::MissingField(_) | ReleaseError::BadTag(_) => {
            pick(language, "the answer wasn't understood", "non se entendeu a resposta").to_owned()
        }
        ReleaseError::Crashed => {
            pick(language, "the check stopped unexpectedly", "a comprobación detívose de forma inesperada").to_owned()
        }
    }
}

/// Why a request failed, in short words: no address, no header.
pub fn http_reason(language: Language, error: &HttpError) -> String {
    let text = match error {
        HttpError::Timeout => pick(language, "the request timed out", "esgotouse o tempo de espera"),
        HttpError::HostNotFound => pick(language, "the server couldn't be found", "non se atopou o servidor"),
        HttpError::ConnectionFailed => pick(language, "the connection failed", "fallou a conexión"),
        HttpError::TooLarge => pick(language, "the answer was too large", "a resposta era demasiado grande"),
        HttpError::NotHttps => pick(language, "the server didn't use HTTPS", "o servidor non usou HTTPS"),
        HttpError::Tls => pick(language, "the secure connection failed", "fallou a conexión segura"),
        HttpError::Status(status) => {
            let code = status.to_string();
            let template = pick(language, "the server answered {code}", "o servidor respondeu {code}");
            return fill(template, &[("code", &code)]);
        }
    };
    text.to_owned()
}

/// Why a download failed (the refusals by checksum and signature have their own sentences).
pub fn download_reason(language: Language, error: &DownloadError) -> String {
    match error {
        DownloadError::Http(error) => http_reason(language, error),
        DownloadError::Disk(_) => {
            pick(language, "it couldn't be saved on this computer", "non se puido gardar neste ordenador").to_owned()
        }
        other => transfer_reason(language, other).to_owned(),
    }
}

/// Why a transfer failed, for the kinds that are not a request's or the disk's.
fn transfer_reason(language: Language, error: &DownloadError) -> &'static str {
    match error {
        DownloadError::TooLarge | DownloadError::Stalled | DownloadError::TookTooLong | DownloadError::Truncated => {
            size_or_time_reason(language, error)
        }
        other => stop_reason(language, other),
    }
}

/// Why a download was too big, too slow, cut short, or its checksum file was unreadable.
fn size_or_time_reason(language: Language, error: &DownloadError) -> &'static str {
    match error {
        DownloadError::TooLarge => {
            pick(language, "the download is larger than allowed", "a descarga é máis grande do permitido")
        }
        DownloadError::Stalled => pick(language, "the download stalled", "a descarga atascouse"),
        DownloadError::TookTooLong => pick(language, "the download took too long", "a descarga tardou demasiado"),
        DownloadError::Truncated => {
            pick(language, "the download didn't arrive whole", "a descarga non chegou completa")
        }
        _ => {
            pick(language, "the checksum file couldn't be read", "non se puido ler o ficheiro de suma de verificación")
        }
    }
}

/// Why a download was stopped, interrupted or refused by its proof.
fn stop_reason(language: Language, error: &DownloadError) -> &'static str {
    match error {
        DownloadError::Cancelled => pick(language, "the download was cancelled", "cancelouse a descarga"),
        DownloadError::Interrupted => {
            pick(language, "the download stopped unexpectedly", "a descarga detívose de forma inesperada")
        }
        DownloadError::ChecksumMismatch => pick(
            language,
            "the download didn't match its checksum",
            "a descarga non coincidiu coa súa suma de verificación",
        ),
        DownloadError::Signature(_) => {
            pick(language, "it isn't signed with the release key", "non está asinada coa chave de publicación")
        }
        DownloadError::BadChecksumFile => size_or_time_reason(language, error),
        DownloadError::Http(_)
        | DownloadError::Disk(_)
        | DownloadError::TooLarge
        | DownloadError::Stalled
        | DownloadError::TookTooLong
        | DownloadError::Truncated => pick(language, "the download failed", "a descarga fallou"),
    }
}

/// Why the program couldn't be replaced. A failed installer has its own sentence, so it gives none here.
pub fn replace_reason(language: Language, error: &InstallError) -> String {
    let text = match error {
        InstallError::Cancelled => pick(language, "the update was cancelled", "cancelouse a actualización"),
        InstallError::Replace(_) | InstallError::Setup { .. } => {
            pick(language, "the file is in use or can't be changed", "o ficheiro está en uso ou non se pode cambiar")
        }
        InstallError::NoPermission => {
            pick(language, "administrator permission wasn't given", "non se deu permiso de administrador")
        }
        InstallError::Administrator { reason: Some(reason), .. } => return helper_reason(language, *reason).to_owned(),
        InstallError::Administrator { reason: None, .. } => pick(
            language,
            "the administrator step couldn't replace the program",
            "o paso de administrador non puido substituír o programa",
        ),
    };
    text.to_owned()
}
