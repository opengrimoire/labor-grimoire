//! How the documents of a person look.

use serde::{Deserialize, Serialize};

/// The letters of a document. The order, the one column and the content are the same in every design.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Design {
    /// Letters without small lines at their ends.
    #[default]
    Sans,
    /// Letters of a book.
    Serif,
    /// The name and the titles have the letters of a book, and the rest does not.
    Mixed,
}

impl Design {
    /// Every design, in the order of the choice.
    pub const ALL: [Self; 3] = [Self::Sans, Self::Serif, Self::Mixed];
}

/// Size of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    /// 8.5 by 11 inches.
    Letter,
    /// 210 by 297 millimeters.
    A4,
}

impl Paper {
    /// The usual paper of a country, as two letters of ISO 3166.
    #[must_use]
    pub fn of(country: &str) -> Self {
        match country {
            "US" | "CA" | "MX" | "CO" | "CL" | "VE" | "PH" | "GT" | "CR" | "SV" | "HN" | "NI"
            | "PA" | "DO" | "PR" => Self::Letter,
            _ => Self::A4,
        }
    }
}

/// What the person chose for all their documents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look {
    /// The letters.
    pub design: Design,
    /// The page. Without a choice, it is the usual one of the country of the person.
    pub paper: Option<Paper>,
}
