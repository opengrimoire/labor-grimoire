//! The letter of an application: what the person wrote in it, and the paragraphs that they keep for other letters.
//!
//! A letter without anything of the person is only a proposal. It becomes theirs with the first change, and from then on
//! the app chooses nothing new in it.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::language::{Language, Words};
use crate::profile::Id;

/// The parts of a letter with words, in their order on the page. The facts are between [`Place::Lead`] and
/// [`Place::Why`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// To whom it is.
    Greeting,
    /// For which job it is.
    Purpose,
    /// Who the person is.
    Opening,
    /// The line above the facts.
    Lead,
    /// Why this company. Only the person can write it, and it is different in each letter.
    Why,
    /// What the person says at the end.
    Closing,
    /// The last words, with the name.
    Farewell,
}

impl Place {
    /// All of them, in order.
    pub const ALL: [Self; 7] = [
        Self::Greeting,
        Self::Purpose,
        Self::Opening,
        Self::Lead,
        Self::Why,
        Self::Closing,
        Self::Farewell,
    ];

    /// Its name in the data.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Greeting => "greeting",
            Self::Purpose => "purpose",
            Self::Opening => "opening",
            Self::Lead => "lead",
            Self::Why => "why",
            Self::Closing => "closing",
            Self::Farewell => "farewell",
        }
    }

    /// Whether other letters can use the same paragraph.
    #[must_use]
    pub const fn is_kept(self) -> bool {
        matches!(self, Self::Opening | Self::Closing)
    }
}

/// What the person put in one place of a letter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case", deny_unknown_fields)]
pub enum Part {
    /// Words for this letter only. Without words, the person took the part out.
    Here {
        /// The words.
        text: String,
        /// The language of the letter when the person wrote them.
        language: Language,
    },
    /// A paragraph that they keep.
    Kept {
        /// Its name.
        id: Id,
    },
}

/// A letter as the person left it. A place without a part has the usual words of the app, or nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Letter {
    /// What the person put in each place.
    pub parts: BTreeMap<Place, Part>,
    /// The facts in their order. Nothing means that the person did not begin the letter.
    pub facts: Option<Vec<Id>>,
}

impl Letter {
    /// Whether the person began it.
    #[must_use]
    pub const fn is_begun(&self) -> bool {
        self.facts.is_some()
    }
}

/// A paragraph that the person keeps for other letters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paragraph {
    /// Its name.
    pub id: Id,
    /// Where it goes. Only a place that [`Place::is_kept`] has paragraphs.
    pub place: Place,
    /// Its words.
    pub words: Words,
    /// The day of the last change.
    pub on: Date,
}

/// What the person does with a letter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum LetterChange {
    /// Writes a part for this letter only. Without words, the part goes away.
    Write {
        /// The part.
        place: Place,
        /// The words.
        text: String,
    },
    /// Puts the usual words back.
    Reset {
        /// The part.
        place: Place,
    },
    /// Takes a paragraph that the person keeps.
    Take {
        /// The name of the paragraph. It knows its place.
        id: Id,
    },
    /// Keeps the words of a part for other letters.
    Keep {
        /// The part.
        place: Place,
    },
    /// Adds a fact at the end.
    AddFact {
        /// The fact.
        id: Id,
    },
    /// Takes a fact out.
    DropFact {
        /// The fact.
        id: Id,
    },
    /// Goes without a letter.
    Discard,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_letter_reads_the_same() {
        let letter = Letter {
            parts: BTreeMap::from([
                (Place::Opening, Part::Kept { id: "p1".into() }),
                (
                    Place::Why,
                    Part::Here {
                        text: "Vivo cerca.".into(),
                        language: Language::Es,
                    },
                ),
            ]),
            facts: Some(vec!["f1".into()]),
        };
        let stored = serde_json::to_string(&letter).expect("a text");
        assert_eq!(
            serde_json::from_str::<Letter>(&stored).expect("a letter"),
            letter
        );
        assert!(letter.is_begun() && !Letter::default().is_begun());
    }

    #[test]
    fn a_place_has_one_name() {
        for place in Place::ALL {
            let name = serde_json::to_value(place).expect("a name");
            assert_eq!(name, place.name());
        }
    }

    #[test]
    fn the_places_are_in_the_order_of_the_page() {
        assert!(Place::ALL.is_sorted());
    }
}
