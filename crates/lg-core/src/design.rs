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
