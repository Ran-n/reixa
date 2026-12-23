/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 21:48:17.581818
+ Revised: 	2026/12/23 21:48:17.581818
*/

//! What the licence screen and Settings › Licence say.

use crate::Language;

/// Where to ask for help with a licence.
pub const SUPPORT: &str = "ran.hash@proton.me";

/// What the licence screen says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    AskForKey,
    InvalidKey,
    InUseElsewhere,
    Revoked,
    /// The licence ended, on this day when known.
    Ended(Option<Day>),
    Withdrawn,
    NeedsInternet,
    Wait {
        minutes: u64,
    },
    /// Activating needs the server.
    Unreachable,
    /// A check that got no answer.
    NotConfirmed,
    NotSaved,
}

/// A day of the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub year: i16,
    /// From 1.
    pub month: i8,
    pub day: i8,
}

const ENGLISH: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const GALICIAN: [&str; 12] = [
    "xaneiro", "febreiro", "marzo", "abril", "maio", "xuño", "xullo", "agosto", "setembro", "outubro", "novembro",
    "decembro",
];

#[must_use]
pub fn date(language: Language, on: Day) -> String {
    let month = usize::try_from(on.month - 1).unwrap_or_default().min(11);
    match language {
        Language::English => format!("{} {} {}", on.day, ENGLISH[month], on.year),
        Language::Galician => format!("{} de {} de {}", on.day, GALICIAN[month], on.year),
    }
}

#[must_use]
pub fn notice(language: Language, notice: &Notice) -> String {
    match language {
        Language::English => english(notice),
        Language::Galician => galician(notice),
    }
}

fn english(notice: &Notice) -> String {
    match notice {
        Notice::AskForKey => "Reixa needs a licence key. Enter the key you received to start using it.".into(),
        Notice::InvalidKey => "That isn't a Reixa licence key. Check it and try again.".into(),
        Notice::InUseElsewhere => format!(
            "This key is already in use on another computer. To move it to this one, write to {SUPPORT} and ask for it to be freed."
        ),
        Notice::Revoked => format!(
            "This licence was cancelled, or this computer was released from it. Enter a new key, or write to {SUPPORT}."
        ),
        Notice::Ended(None) => format!("This licence has ended. To extend it, write to {SUPPORT}."),
        Notice::Ended(Some(on)) => {
            format!("This licence ended on {}. To extend it, write to {SUPPORT}.", date(Language::English, *on))
        }
        Notice::Withdrawn => format!("Reixa licences can't be used at the moment. Write to {SUPPORT} for help."),
        Notice::NeedsInternet => {
            "Reixa needs to confirm its licence online. Connect to the internet and press Check now.".into()
        }
        Notice::Wait { minutes } => format!("Too many attempts. Try again in {minutes} min."),
        Notice::Unreachable => {
            "The licence server can't be reached. Check your internet connection and try again.".into()
        }
        Notice::NotConfirmed => {
            "The licence couldn't be confirmed: the licence server can't be reached. Check your internet connection and try again.".into()
        }
        Notice::NotSaved => format!(
            "The licence couldn't be saved on this computer. Try again; if it keeps failing, write to {SUPPORT}."
        ),
    }
}

fn galician(notice: &Notice) -> String {
    match notice {
        Notice::AskForKey => "Reixa precisa unha clave de licenza. Escribe a que recibiches para comezar a usalo.".into(),
        Notice::InvalidKey => "Esa non é unha clave de licenza de Reixa. Revísaa e téntao de novo.".into(),
        Notice::InUseElsewhere => format!(
            "Esta clave xa se está a usar noutro ordenador. Para pasala a este, escribe a {SUPPORT} e pide que a liberen."
        ),
        Notice::Revoked => format!(
            "Esta licenza cancelouse, ou este ordenador deixou de tela. Escribe unha clave nova ou contacta con {SUPPORT}."
        ),
        Notice::Ended(None) => format!("Esta licenza rematou. Para ampliala, escribe a {SUPPORT}."),
        Notice::Ended(Some(on)) => {
            format!("Esta licenza rematou o {}. Para ampliala, escribe a {SUPPORT}.", date(Language::Galician, *on))
        }
        Notice::Withdrawn => {
            format!("Agora mesmo non se poden usar as licenzas de Reixa. Escribe a {SUPPORT} se precisas axuda.")
        }
        Notice::NeedsInternet => {
            "Reixa ten que confirmar a súa licenza en liña. Conéctate a internet e preme Comprobar agora.".into()
        }
        Notice::Wait { minutes } => format!("Demasiados intentos. Téntao de novo en {minutes} min."),
        Notice::Unreachable => {
            "Non se pode contactar co servidor de licenzas. Comproba a conexión a internet e téntao de novo.".into()
        }
        Notice::NotConfirmed => {
            "Non se puido confirmar a licenza: non se pode contactar co servidor de licenzas. Comproba a conexión a internet e téntao de novo.".into()
        }
        Notice::NotSaved => format!(
            "Non se puido gardar a licenza neste ordenador. Téntao de novo; se segue fallando, escribe a {SUPPORT}."
        ),
    }
}

#[must_use]
pub fn help(language: Language) -> String {
    match language {
        Language::English => format!("Need a key, or help with yours? Write to {SUPPORT}."),
        Language::Galician => format!("Precisas unha clave, ou axuda coa túa? Escribe a {SUPPORT}."),
    }
}

/// "Active · permanent"; a test licence says so.
#[must_use]
pub fn standing(language: Language, kind: Kind, ends: Option<Day>) -> String {
    let term = match (language, ends) {
        (Language::English, None) => "permanent".to_owned(),
        (Language::Galician, None) => "permanente".to_owned(),
        (Language::English, Some(on)) => format!("ends on {}", date(language, on)),
        (Language::Galician, Some(on)) => format!("remata o {}", date(language, on)),
    };
    let kind = match (language, kind) {
        (Language::English, Kind::Real) => "Active",
        (Language::English, Kind::Test) => "Test licence",
        (Language::Galician, Kind::Real) => "Activa",
        (Language::Galician, Kind::Test) => "Licenza de proba",
    };
    format!("{kind} · {term}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Real,
    Test,
}

/// How long Reixa works without internet.
#[must_use]
pub fn offline(language: Language, until: Day) -> String {
    let until = date(language, until);
    match language {
        Language::English => {
            format!("Works without internet until {until}; it renews itself whenever you're online.")
        }
        Language::Galician => {
            format!("Funciona sen internet ata o {until}; renóvase soa cando tes conexión.")
        }
    }
}

/// Said instead when that day is near.
#[must_use]
pub fn connect_soon(language: Language, before: Day) -> String {
    let before = date(language, before);
    match language {
        Language::English => {
            format!("Connect to the internet before {before}, or Reixa will stop until it can confirm its licence.")
        }
        Language::Galician => {
            format!("Conéctate a internet antes do {before}, ou Reixa parará ata que poida confirmar a súa licenza.")
        }
    }
}
