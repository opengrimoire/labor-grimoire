//! A document to PDF.

use typst::foundations::Smart;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

use crate::DocumentError;
use crate::model::Document;
use crate::page::{explain, lay_out, missing_signs};

/// The program that wrote the file, in its properties.
const CREATOR: &str = "Labor Grimoire";

/// A PDF with the number of its pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pdf {
    /// The file.
    pub bytes: Vec<u8>,
    /// How many pages it has.
    pub pages: usize,
}

/// Writes a document as a PDF that follows PDF/UA-1, so that a screen reader and a machine can read it.
///
/// # Errors
///
/// Fails if the font does not have a sign of the text, if Typst refuses the page or if the file breaks a rule of the
/// standard.
pub fn write(document: &Document) -> Result<Pdf, DocumentError> {
    let missing = missing_signs(document);
    if !missing.is_empty() {
        return Err(DocumentError::Signs(missing));
    }
    let laid_out = lay_out(document)?;
    let options = PdfOptions {
        creator: Smart::Custom(Some(CREATOR.to_owned())),
        standards: PdfStandards::new(&[PdfStandard::Ua_1])
            .map_err(|error| DocumentError::Layout(error.message().to_string()))?,
        ..PdfOptions::default()
    };
    let bytes = typst_pdf::pdf(&laid_out, &options).map_err(|errors| explain(&errors))?;
    Ok(Pdf {
        bytes,
        pages: laid_out.pages().len(),
    })
}
