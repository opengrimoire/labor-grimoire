//! Documents of a person. One model gives the PDF, the DOCX and the plain text, so all of them say the same in the
//! same order.

pub mod compose;
pub mod docx;
pub mod model;
mod names;
pub mod pdf;
pub mod read_back;

/// Why a document could not be written. Each one is an error of the app and not of the person.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DocumentError {
    /// Typst refused the page or its accessibility rules.
    #[error("the page could not be laid out: {0}")]
    Layout(String),
    /// A part of the file could not be written.
    #[error("the file could not be written: {0}")]
    Write(String),
}
