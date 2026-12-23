/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:35:19.008592
+ Revised: 	2026/12/23 21:48:18.327355
*/

//! The banner's sentences: a download, its install, the offer and the update made.

use crate::Language;
use reixa_update::Progress;

use super::reasons::mebibytes;
use super::words::{fill, pick};

/// While the program downloads: a percentage, a size, or nothing when neither is known.
pub fn downloading(language: Language, version: &str, progress: Option<Progress>) -> String {
    let template = pick(language, "Downloading Reixa {version}…", "Descargando Reixa {version}…");
    let line = fill(template, &[("version", version)]);
    match progress {
        None => line,
        Some(Progress::Percent(percent)) => format!("{line} {percent} %"),
        Some(Progress::Bytes(bytes)) => format!("{line} {} MiB", mebibytes(language, bytes)),
    }
}

/// While the verified program is put in place.
pub fn installing(language: Language, version: &str) -> String {
    let template = pick(language, "Installing Reixa {version}…", "Instalando Reixa {version}…");
    fill(template, &[("version", version)])
}

/// Once the update is installed and waits for the restart.
pub fn installed(language: Language, version: &str) -> String {
    let template = pick(
        language,
        "Reixa {version} is installed. It starts when you close Reixa.",
        "Reixa {version} está instalado. Iniciarase cando peches Reixa.",
    );
    fill(template, &[("version", version)])
}

/// Shown once after an update, until its ×.
pub fn updated(language: Language, version: &str) -> String {
    let template = pick(language, "Updated to Reixa {version}.", "Actualizado a Reixa {version}.");
    fill(template, &[("version", version)])
}

/// Offering a newer version.
pub fn offer(language: Language, version: &str) -> String {
    let template = pick(language, "Reixa {version} is available.", "Xa está dispoñible Reixa {version}.");
    fill(template, &[("version", version)])
}

/// While an old all-users copy of Reixa is still installed beside this one: its icons open it.
pub fn old_copy(language: Language, location: &str) -> String {
    let template = pick(
        language,
        "An old Reixa for all users is still in {location}; its icons open the old version.",
        "Aínda hai unha versión antiga de Reixa para todos os usuarios en {location}; as súas iconas abren a versión antiga.",
    );
    fill(template, &[("location", location)])
}
