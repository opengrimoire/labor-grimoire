//! A document to PDF with Typst.

use std::sync::LazyLock;

use serde::Serialize;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

use crate::model::{BETWEEN_CONTACTS, Document};
use crate::{DocumentError, MissingSign};

/// The page. It is part of the program, and the text of the person reaches it only as data.
const PAGE: &str = include_str!("cv.typ");
/// The fonts of the page, each one with all its weights.
const FONTS: [&[u8]; 1] = [include_bytes!("../fonts/SourceSans3.ttf")];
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

/// Counts the pages of a document without writing the file. A sign that the font does not have counts as an empty box.
///
/// # Errors
///
/// Fails if Typst refuses the page.
pub fn pages(document: &Document) -> Result<usize, DocumentError> {
    Ok(lay_out(document)?.pages().len())
}

/// The signs that the page cannot show, each one once for each fact that has it.
#[must_use]
pub fn missing_signs(document: &Document) -> Vec<MissingSign> {
    let mut missing = Vec::new();
    document.each_text(|source, text| {
        for sign in text.chars() {
            let is_known = SHARED
                .fonts
                .iter()
                .any(|font| font.info().coverage.contains(u32::from(sign)));
            let one = MissingSign {
                sign,
                source: source.cloned(),
            };
            if !is_known && !missing.contains(&one) {
                missing.push(one);
            }
        }
    });
    missing
}

/// Forgets the pages that Typst remembers to be fast. Without this, the memory grows with every new document.
pub fn forget() {
    comemo::evict(0);
}

fn lay_out(document: &Document) -> Result<PagedDocument, DocumentError> {
    let page = Page::new(document)?;
    typst::compile::<PagedDocument>(&page)
        .output
        .map_err(|errors| explain(&errors))
}

fn explain(errors: &[SourceDiagnostic]) -> DocumentError {
    let messages: Vec<&str> = errors.iter().map(|error| error.message.as_str()).collect();
    DocumentError::Layout(messages.join("; "))
}

/// What the page needs from the document, with what the model leaves to the writers.
#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct Data<'a> {
    #[serde(flatten)]
    document: &'a Document,
    between_contacts: &'static str,
}

/// Everything that stays the same between two documents.
struct Shared {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    page: Source,
    data: FileId,
}

static SHARED: LazyLock<Shared> = LazyLock::new(|| {
    let fonts: Vec<Font> = FONTS
        .into_iter()
        .flat_map(|font| Font::iter(Bytes::new(font)))
        .collect();
    Shared {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        page: Source::new(file("cv.typ"), PAGE.to_owned()),
        data: file("data.json"),
    }
});

fn file(name: &str) -> FileId {
    let path = VirtualPath::new(name).expect("a plain name of a file");
    RootedPath::new(VirtualRoot::Project, path).intern()
}

/// The whole world of a document: the page, its data and the fonts. It has no disk, no network and no clock.
struct Page {
    data: Bytes,
}

impl Page {
    fn new(document: &Document) -> Result<Self, DocumentError> {
        let data = Data {
            document,
            between_contacts: BETWEEN_CONTACTS,
        };
        serde_json::to_vec(&data)
            .map(|data| Self {
                data: Bytes::new(data),
            })
            .map_err(|error| DocumentError::Layout(error.to_string()))
    }
}

impl World for Page {
    fn library(&self) -> &LazyHash<Library> {
        &SHARED.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &SHARED.book
    }

    fn main(&self) -> FileId {
        SHARED.page.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == SHARED.page.id() {
            Ok(SHARED.page.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == SHARED.data {
            Ok(self.data.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        SHARED.fonts.get(index).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}
