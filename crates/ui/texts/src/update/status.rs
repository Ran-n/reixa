/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:25:42.174947
+ Revised: 	2026/12/23 21:48:19.069871
*/

//! Settings › Updates: the version line and what the last check found.

use crate::Language;
use reixa_update::{ReleaseError, Status};

use super::reasons::release_reason;
use super::words::{fill, pick};

/// The running version and which build it is (`target` is `None` for a build from source).
pub fn version_line(language: Language, version: &str, target: Option<&str>) -> String {
    match target {
        Some(target) => fill(
            pick(
                language,
                "Version {version} · release build for {target}",
                "Versión {version} · versión publicada para {target}",
            ),
            &[("version", version), ("target", target)],
        ),
        None => fill(
            pick(
                language,
                "Version {version} · built from source",
                "Versión {version} · compilada desde o código fonte",
            ),
            &[("version", version)],
        ),
    }
}

/// What the last check found, with the time it ended (`checked`, "14:02").
pub fn status_line(language: Language, status: Option<&Status>, checked: &str) -> String {
    match status {
        None => pick(language, "Not checked for updates yet.", "Aínda non se buscaron actualizacións.").to_owned(),
        Some(Status::SourceBuild) => pick(
            language,
            "This copy was built from source. Update it with git pull and a new build.",
            "Esta copia compilouse desde o código fonte. Actualízaa con git pull e unha nova compilación.",
        )
        .to_owned(),
        Some(Status::UpToDate) => up_to_date_line(language, checked),
        Some(Status::Available(offer)) => available_line(language, &offer.release.version.to_string(), checked),
        Some(Status::NoBuild(version)) => no_build_line(language, &version.to_string()),
        Some(Status::Skipped(version)) => skipped_line(language, &version.to_string(), checked),
        Some(Status::Failed(reasons)) => check_failed(language, reasons),
    }
}

fn up_to_date_line(language: Language, checked: &str) -> String {
    fill(
        pick(language, "Reixa is up to date (checked {time}).", "Reixa está ao día (comprobado ás {time})."),
        &[("time", checked)],
    )
}

fn available_line(language: Language, version: &str, checked: &str) -> String {
    fill(
        pick(
            language,
            "Reixa {version} is available (checked {time}).",
            "Xa está dispoñible Reixa {version} (comprobado ás {time}).",
        ),
        &[("version", version), ("time", checked)],
    )
}

fn no_build_line(language: Language, version: &str) -> String {
    fill(
        pick(
            language,
            "Reixa {version} is out, but has no build for this system yet.",
            "Saíu Reixa {version}, pero aínda non hai versión para este sistema.",
        ),
        &[("version", version)],
    )
}

fn skipped_line(language: Language, version: &str, checked: &str) -> String {
    fill(
        pick(
            language,
            "Reixa {version} is available; you chose to skip it (checked {time}).",
            "Xa está dispoñible Reixa {version}; escolliches saltala (comprobado ás {time}).",
        ),
        &[("version", version), ("time", checked)],
    )
}

/// Every source's reason for failing, in order: "Couldn't check for updates: GitHub: …; GitLab: ….".
pub fn check_failed(language: Language, reasons: &[(String, ReleaseError)]) -> String {
    let listed: Vec<String> =
        reasons.iter().map(|(source, error)| format!("{source}: {}", release_reason(language, error))).collect();
    fill(
        pick(language, "Couldn't check for updates: {reasons}.", "Non se puideron buscar actualizacións: {reasons}."),
        &[("reasons", &listed.join("; "))],
    )
}
