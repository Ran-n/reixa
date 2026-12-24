/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 19:14:41.890338
+ Revised: 	2026/12/24 23:35:34.716397
*/

//! The administrator's copy's reasons, as one sentence each for the banner.

use crate::Language;
use reixa_update::HelperReason;

use super::words::pick;

/// Why the administrator's copy refused or failed.
pub(super) fn helper_reason(language: Language, reason: HelperReason) -> &'static str {
    let [english, galician] = sentences(reason);
    pick(language, english, galician)
}

/// The sentence for a reason in English and Galician, in that order.
fn sentences(reason: HelperReason) -> [&'static str; 2] {
    match reason {
        HelperReason::Refused => {
            ["the download couldn't be read safely", "non se puido ler a descarga de forma segura"]
        }
        HelperReason::Unsigned => [
            "the download isn't signed with Reixa's release key",
            "a descarga non está asinada coa chave de publicación de Reixa",
        ],
        HelperReason::WrongStatement => {
            ["the signature is for another version or file", "a sinatura é doutra versión ou ficheiro"]
        }
        HelperReason::NotNewer => {
            ["it isn't newer than the running version", "non é máis recente que a versión en uso"]
        }
        HelperReason::Checksum => [
            "the copy beside the program doesn't match the download",
            "a copia xunto ao programa non coincide coa descarga",
        ],
        HelperReason::ReplaceFailed => {
            ["the old program couldn't be replaced", "non se puido substituír o programa anterior"]
        }
        HelperReason::Record => [
            "the installed-app record couldn't be updated",
            "non se puido actualizar o rexistro da aplicación instalada",
        ],
        HelperReason::Busy => {
            ["another installer of Reixa is still running", "aínda está en marcha outro instalador de Reixa"]
        }
        HelperReason::Setup => ["the installer couldn't be started", "non se puido iniciar o instalador"],
    }
}
