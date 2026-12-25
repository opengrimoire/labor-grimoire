//! Languages of the interface and of the documents.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::text::is_same;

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
    fn a_missing_wording_falls_back_to_the_other_language_and_says_so() {
        let words = Words::one(Language::Es, "Recepcionista");
        assert_eq!(words.get(Language::En), None);
        assert_eq!(
            words.best(Language::En),
            Some((Language::Es, "Recepcionista"))
        );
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
