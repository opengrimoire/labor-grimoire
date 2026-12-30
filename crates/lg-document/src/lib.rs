//! Documents of a person. One model gives the PDF, the DOCX and the plain text, so all of them say the same in the
//! same order.

pub mod compose;
pub mod docx;
pub mod image;
pub mod letter;
pub mod model;
mod names;
pub mod page;
pub mod pdf;
pub mod read_back;

use lg_core::profile::Id;

/// A sign that the font of the page does not have, such as an emoji or a Chinese character.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct MissingSign {
    /// The sign.
    pub sign: char,
    /// The fact, entry or introduction that has it. Nothing means the name or the contact details.
    pub source: Option<Id>,
}

/// Why a document could not be written. Only the first one is something that the person can change.
///
/// The messages never have words of the person, because they can end in a log.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DocumentError {
    /// The page would have an empty box in the place of these signs.
    #[error("the font does not have {} signs of the text", .0.len())]
    Signs(Vec<MissingSign>),
    /// Typst refused the page or its accessibility rules. The reason can quote the text.
    #[error("the page could not be laid out")]
    Layout(String),
    /// A part of the file could not be written.
    #[error("the file could not be written: {0}")]
    Write(String),
}
