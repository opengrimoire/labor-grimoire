//! Languages of the interface and of the documents.

use serde::{Deserialize, Serialize};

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
}
