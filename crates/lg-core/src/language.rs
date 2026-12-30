//! Languages of the interface and of the documents.

use std::cmp::Ordering;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::text::{is_same, words};

/// Common words that one language has and the other does not.
const SPANISH: [&str; 14] = [
    "de", "la", "el", "los", "las", "y", "del", "con", "para", "por", "una", "mis", "en", "al",
];
const ENGLISH: [&str; 12] = [
    "the", "and", "of", "for", "with", "to", "in", "my", "from", "an", "by", "at",
];
/// Words of names of jobs that one language has and the other does not. A word that both use, or that names of jobs in
/// Spanish take from English, is in no list.
const SPANISH_WORK: [&str; 64] = [
    "abogada",
    "abogado",
    "administrativa",
    "administrativo",
    "agente",
    "almacen",
    "analista",
    "asesor",
    "asesora",
    "asistente",
    "atencion",
    "auxiliar",
    "ayudante",
    "cajera",
    "cajero",
    "calidad",
    "chofer",
    "cliente",
    "clientes",
    "cobranza",
    "cocinera",
    "cocinero",
    "compras",
    "comercial",
    "contabilidad",
    "contador",
    "contadora",
    "coordinador",
    "coordinadora",
    "datos",
    "desarrollador",
    "desarrolladora",
    "disenador",
    "disenadora",
    "ejecutiva",
    "ejecutivo",
    "encargada",
    "encargado",
    "enfermera",
    "enfermero",
    "especialista",
    "gerente",
    "ingeniera",
    "ingeniero",
    "jefa",
    "jefe",
    "mantenimiento",
    "mercadotecnia",
    "nomina",
    "obra",
    "operador",
    "operadora",
    "pasante",
    "practicante",
    "produccion",
    "promotor",
    "promotora",
    "recepcionista",
    "recursos",
    "soporte",
    "tecnico",
    "vendedor",
    "vendedora",
    "ventas",
];
const ENGLISH_WORK: [&str; 55] = [
    "accountant",
    "accounting",
    "administrative",
    "advisor",
    "analyst",
    "apprentice",
    "architect",
    "assistant",
    "associate",
    "bookkeeper",
    "buyer",
    "care",
    "clerk",
    "consultant",
    "cook",
    "coordinator",
    "customer",
    "delivery",
    "designer",
    "developer",
    "development",
    "driver",
    "electrician",
    "engineer",
    "engineering",
    "executive",
    "head",
    "human",
    "intern",
    "internship",
    "lawyer",
    "learning",
    "nurse",
    "officer",
    "operations",
    "operator",
    "planner",
    "president",
    "receptionist",
    "recruiter",
    "representative",
    "research",
    "researcher",
    "resources",
    "sales",
    "scientist",
    "security",
    "services",
    "specialist",
    "strategy",
    "teacher",
    "technician",
    "warehouse",
    "worker",
    "writer",
];
const SPANISH_LETTERS: [char; 14] = [
    'á', 'é', 'í', 'ó', 'ú', 'ñ', 'Á', 'É', 'Í', 'Ó', 'Ú', 'Ñ', '¿', '¡',
];

/// A language that the app has complete texts for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Spanish.
    Es,
    /// English.
    En,
}

impl Language {
    /// Every language.
    pub const ALL: [Self; 2] = [Self::Es, Self::En];

    /// The language that has more of its common words in the texts. Without a difference, a letter that only Spanish has
    /// tells it.
    #[must_use]
    pub fn of(texts: impl IntoIterator<Item = String>) -> Self {
        let (mut spanish, mut english, mut has_letter) = (0, 0, false);
        for text in texts {
            has_letter = has_letter || text.contains(SPANISH_LETTERS);
            for word in words(&text) {
                spanish += usize::from(SPANISH.contains(&word.plain.as_str()));
                english += usize::from(ENGLISH.contains(&word.plain.as_str()));
            }
        }
        if spanish > english || (spanish == english && has_letter) {
            Self::Es
        } else {
            Self::En
        }
    }

    /// The language of a short name, such as the name of a job. Nothing when its words do not tell it.
    #[must_use]
    pub fn of_name(name: &str) -> Option<Self> {
        let words = words(name);
        let count = |all: &[&[&str]]| {
            words
                .iter()
                .filter(|word| all.iter().any(|some| some.contains(&word.plain.as_str())))
                .count()
        };
        let spanish = count(&[&SPANISH, &SPANISH_WORK]);
        let english = count(&[&ENGLISH, &ENGLISH_WORK]);
        match spanish.cmp(&english) {
            Ordering::Greater => Some(Self::Es),
            Ordering::Less => Some(Self::En),
            Ordering::Equal => None,
        }
    }

    /// The other language, for a text that has no wording in this one.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Es => Self::En,
            Self::En => Self::Es,
        }
    }
}

/// A text in one or more languages. A document uses exactly one of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    /// The text in Spanish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub es: Option<String>,
    /// The text in English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<String>,
}

impl Words {
    /// A text in one language.
    #[must_use]
    pub fn one(language: Language, text: impl Into<String>) -> Self {
        let mut words = Self::default();
        words.set(language, text);
        words
    }

    /// The text in a language, if it exists.
    #[must_use]
    pub fn get(&self, language: Language) -> Option<&str> {
        match language {
            Language::Es => self.es.as_deref(),
            Language::En => self.en.as_deref(),
        }
    }

    /// The text in a language, or in the other one when that is the only text.
    #[must_use]
    pub fn best(&self, language: Language) -> Option<(Language, &str)> {
        [language, language.other()]
            .into_iter()
            .find_map(|language| self.get(language).map(|text| (language, text)))
    }

    /// Writes the text in a language. An empty text removes it.
    pub fn set(&mut self, language: Language, text: impl Into<String>) {
        let text = text.into();
        let place = match language {
            Language::Es => &mut self.es,
            Language::En => &mut self.en,
        };
        *place = (!text.trim().is_empty()).then_some(text);
    }

    /// Every text with its language.
    pub fn iter(&self) -> impl Iterator<Item = (Language, &str)> {
        Language::ALL
            .into_iter()
            .filter_map(|language| self.get(language).map(|text| (language, text)))
    }

    /// Tells whether there is no text at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.es.is_none() && self.en.is_none()
    }
}

/// A spoken language that has a name in every language of the documents.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spoken {
    code: String,
    es: String,
    en: String,
}

/// The interface reads the same file, for the list of languages that a person can add.
static SPOKEN: LazyLock<Vec<Spoken>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("spoken.json")).expect("a test reads the same table")
});

/// The spoken languages that the app knows: the code of each one, and its name in Spanish and in English.
pub fn spoken_names() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    SPOKEN
        .iter()
        .map(|spoken| (spoken.code.as_str(), spoken.es.as_str(), spoken.en.as_str()))
}

/// The name of a spoken language in every language of the documents, when a text is only that name. A text that says more
/// than the name stays as it is, because nothing here can translate it.
///
/// The code is the one of ISO 639.
#[must_use]
pub fn spoken_name(code: &str, language: Language, text: &str) -> Words {
    let mut words = Words::one(language, text);
    let Some(spoken) = SPOKEN.iter().find(|spoken| spoken.code == code) else {
        return words;
    };
    let name = |language| match language {
        Language::Es => &spoken.es,
        Language::En => &spoken.en,
    };
    if is_same(name(language), text) {
        words.set(language.other(), name(language.other()).as_str());
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_job_tells_its_language_or_nothing() {
        for (name, language) in [
            ("Ejecutivo de Ventas", Some(Language::Es)),
            ("Técnico en Mantenimiento", Some(Language::Es)),
            ("Ingeniera de datos", Some(Language::Es)),
            ("Senior Software Engineer", Some(Language::En)),
            ("Customer Care Representative (Mérida)", Some(Language::En)),
            ("Product Manager", None),
            ("Pflegefachkraft (m/w/d)", None),
            ("", None),
        ] {
            assert_eq!(Language::of_name(name), language, "{name}");
        }
    }

    #[test]
    fn a_missing_wording_falls_back_to_the_other_language_and_says_so() {
        let words = Words::one(Language::Es, "Recepcionista");
        assert_eq!(words.get(Language::En), None);
        assert_eq!(
            words.best(Language::En),
            Some((Language::Es, "Recepcionista"))
        );
    }

    #[test]
    fn a_short_text_without_common_words_still_has_a_language() {
        let of = |lines: &[&str]| Language::of(lines.iter().map(|line| (*line).to_owned()));
        assert_eq!(
            of(&["Experiencia", "Idiomas", "Atendí a 60 huéspedes"]),
            Language::Es
        );
        assert_eq!(of(&["Experience", "Served 60 guests"]), Language::En);
        assert_eq!(of(&["Trained the team of José Peña"]), Language::En);
    }

    #[test]
    fn an_empty_text_is_not_a_wording() {
        let mut words = Words::one(Language::En, "Receptionist");
        words.set(Language::En, "  ");
        assert!(words.is_empty());
    }

    #[test]
    fn the_name_of_a_spoken_language_is_known_in_both_languages() {
        let spanish = spoken_name("en", Language::Es, "inglés");
        assert_eq!(spanish.get(Language::Es), Some("inglés"));
        assert_eq!(spanish.get(Language::En), Some("English"));
        let more = spoken_name("en", Language::Es, "Inglés técnico");
        assert_eq!(more, Words::one(Language::Es, "Inglés técnico"));
        let codes: std::collections::BTreeSet<&str> =
            SPOKEN.iter().map(|spoken| spoken.code.as_str()).collect();
        assert_eq!(codes.len(), SPOKEN.len());
    }
}
