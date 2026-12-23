/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.096542
+ Revised: 	2026/12/23 21:48:18.075917
*/

//! The problem sentences: a refused or failed download, a failed replacement, an installer or a
//! restart that didn't finish. Each names the release page to download the program from by hand.

use crate::Language;
use reixa_update::{DownloadError, InstallError};

use super::reasons::{download_reason, replace_reason};
use super::words::{fill, pick};

/// A download refused by its checksum: nothing was installed.
pub fn checksum_refused(language: Language, version: &str) -> String {
    let template = pick(
        language,
        "The download of Reixa {version} didn't match its checksum, so it wasn't installed.",
        "A descarga de Reixa {version} non coincidiu coa súa suma de verificación, así que non se instalou.",
    );
    fill(template, &[("version", version)])
}

/// A download not signed by a trusted release key: nothing was installed.
pub fn signature_refused(language: Language, version: &str) -> String {
    let template = pick(
        language,
        "The download of Reixa {version} isn't signed with Reixa's release key, so it wasn't installed.",
        "A descarga de Reixa {version} non está asinada coa chave de publicación de Reixa, así que non se instalou.",
    );
    fill(template, &[("version", version)])
}

/// A download that failed for another reason.
pub fn download_failed(language: Language, version: &str, error: &DownloadError, page: &str) -> String {
    let reason = download_reason(language, error);
    let template = pick(
        language,
        "Reixa {version} couldn't be downloaded: {reason}. Try again, or download it from {page}",
        "Non se puido descargar Reixa {version}: {reason}. Téntao de novo ou descárgao desde {page}",
    );
    fill(template, &[("version", version), ("reason", &reason), ("page", page)])
}

/// The program couldn't be replaced at `path`.
pub fn replace_failed(language: Language, path: &str, error: &InstallError, page: &str) -> String {
    let reason = replace_reason(language, error);
    let template = pick(
        language,
        "Reixa couldn't replace itself at {path}: {reason}. Download it from the release page instead: {page}",
        "Reixa non se puido substituír en {path}: {reason}. Descárgao desde a páxina da versión: {page}",
    );
    fill(template, &[("path", path), ("reason", &reason), ("page", page)])
}

/// The installer started on the way out stopped before it finished; its log says why.
pub fn setup_stopped(language: Language, version: &str, log: &str, page: &str) -> String {
    let template = pick(
        language,
        "Reixa {version} couldn't be installed: its installer stopped before it finished (its log: {log}). Download it from the release page instead: {page}",
        "Non se puido instalar Reixa {version}: o seu instalador detívose antes de rematar (o seu rexistro: {log}). Descárgao desde a páxina da versión: {page}",
    );
    fill(template, &[("version", version), ("log", log), ("page", page)])
}

/// The installer couldn't be started on the way out: nothing was installed.
pub fn setup_not_started(language: Language, version: &str, page: &str) -> String {
    let template = pick(
        language,
        "Reixa {version} couldn't be installed: its installer couldn't be started. Download it from the release page instead: {page}",
        "Non se puido instalar Reixa {version}: non se puido iniciar o seu instalador. Descárgao desde a páxina da versión: {page}",
    );
    fill(template, &[("version", version), ("page", page)])
}

/// The program was replaced, but couldn't be started as the app closed.
pub fn restart_failed(language: Language) -> String {
    pick(
        language,
        "Reixa was updated, but couldn't open again by itself. Open it again from the Start menu or its folder.",
        "Reixa actualizouse, pero non se puido abrir de novo só. Ábreo de novo desde o menú Inicio ou desde o seu cartafol.",
    )
    .to_owned()
}

/// The old all-users copy couldn't be removed; `reason` says why, and where to remove it by hand.
pub fn old_copy_not_removed(language: Language, reason: &str) -> String {
    let template = pick(
        language,
        "The old copy couldn't be removed: {reason}. Remove “reixa” in Windows Settings › Apps instead.",
        "Non se puido quitar a copia antiga: {reason}. Quita «reixa» en Configuración de Windows › Aplicacións.",
    );
    fill(template, &[("reason", reason)])
}

/// The reason when the user said no to the administrator prompt for the old copy.
pub fn old_copy_declined(language: Language) -> &'static str {
    pick(language, "administrator permission wasn't given", "non se concedeu o permiso de administrador")
}

/// The reason when the old copy's uninstaller ran and failed, or couldn't start.
pub fn old_copy_failed(language: Language) -> &'static str {
    pick(language, "its uninstaller stopped", "o seu desinstalador parou")
}
