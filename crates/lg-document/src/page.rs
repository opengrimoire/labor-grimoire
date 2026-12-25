//! The page of a document, laid out with Typst. The PDF and the image of the screen come from it, so they are the same.

use std::sync::LazyLock;

use serde::Serialize;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::model::{BETWEEN_CONTACTS, Document};
use crate::{DocumentError, MissingSign};

/// The page. It is part of the program, and the text of the person reaches it only as data.
pub(crate) const PAGE: &str = include_str!("cv.typ");
/// The fonts of the page, each one with all its weights.
const FONTS: [&[u8]; 2] = [
    include_bytes!("../fonts/SourceSans3.ttf"),
    include_bytes!("../fonts/SourceSerif4.ttf"),
];
/// Typst remembers its work to be fast. What the last layouts did not use is forgotten, or the memory would grow with
/// every new document. To fit a CV takes about this number of layouts.
const REMEMBERED_LAYOUTS: usize = 12;

/// How the room between the parts grows: all of it, or else as much as fits.
const ROOM_STEPS: [f64; 4] = [1.0, 0.5, 0.25, 0.125];

/// Counts the pages that a document needs, without writing the file. A sign that the font does not have counts as an
/// empty box.
///
/// # Errors
///
/// Fails if Typst refuses the page.
pub fn count(document: &Document) -> Result<usize, DocumentError> {
    Ok(lay_out_with(document, 0.0)?.pages().len())
}

/// The signs that the page cannot show, each one once for each fact that has it. A font lends its signs to the others.
#[must_use]
pub fn missing_signs(document: &Document) -> Vec<MissingSign> {
    let mut missing = Vec::new();
    document.each_text(|source, text| {
        for sign in text.chars() {
            let one = MissingSign {
                sign,
                source: source.cloned(),
            };
            if !has_sign(sign) && !missing.contains(&one) {
                missing.push(one);
            }
        }
    });
    missing
}

/// Whether one of the fonts has a sign.
pub(crate) fn has_sign(sign: char) -> bool {
    let mut fonts = SHARED.fonts.iter();
    fonts.any(|font| font.info().coverage.contains(u32::from(sign)))
}

/// Lays a document out with the widest spaces that do not need one more page.
pub(crate) fn lay_out(document: &Document) -> Result<PagedDocument, DocumentError> {
    Ok(fill(document)?.0)
}

/// How much room the parts of a document have between them, from 0 to 1.
pub(crate) fn room(document: &Document) -> Result<f64, DocumentError> {
    Ok(fill(document)?.1)
}

fn fill(document: &Document) -> Result<(PagedDocument, f64), DocumentError> {
    let mut best = lay_out_with(document, 0.0)?;
    let pages = best.pages().len();
    let mut room = 0.0;
    for step in ROOM_STEPS {
        let wider = lay_out_with(document, room + step)?;
        if wider.pages().len() <= pages {
            best = wider;
            room += step;
        }
        if room >= 1.0 {
            break;
        }
    }
    Ok((best, room))
}

fn lay_out_with(document: &Document, room: f64) -> Result<PagedDocument, DocumentError> {
    let page = Page::new(document, room)?;
    let laid_out = typst::compile::<PagedDocument>(&page).output;
    comemo::evict(REMEMBERED_LAYOUTS);
    laid_out.map_err(|errors| explain(&errors))
}

pub(crate) fn explain(errors: &[SourceDiagnostic]) -> DocumentError {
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
    room: f64,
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
    fn new(document: &Document, room: f64) -> Result<Self, DocumentError> {
        let data = Data {
            document,
            between_contacts: BETWEEN_CONTACTS,
            room,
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

#[cfg(test)]
mod tests {
    use lg_core::design::Design;
    use lg_core::language::{Language, Words};
    use lg_core::profile::Profile;
    use typst::layout::{Abs, Frame, FrameItem, Point};

    use super::*;
    use crate::compose::{Content, compose};

    /// The lines of a page from top to bottom, each one with its height on the page.
    fn lines(frame: &Frame, origin: Point, found: &mut Vec<(Abs, String)>) {
        for (place, item) in frame.items() {
            let place = origin + *place;
            match item {
                FrameItem::Group(group) => lines(&group.frame, place, found),
                FrameItem::Text(text) => match found.last_mut() {
                    Some((y, line)) if (*y - place.y).abs() < Abs::pt(1.0) => {
                        line.push_str(&text.text);
                    }
                    _ => found.push((place.y, text.text.to_string())),
                },
                _ => {}
            }
        }
    }

    #[test]
    fn typst_can_read_only_the_page_and_its_data() {
        let page = Page {
            data: Bytes::new(b"{}".to_vec()),
        };
        assert!(page.source(SHARED.page.id()).is_ok());
        assert!(page.file(SHARED.data).is_ok());
        for name in ["style.csl", "books.bib", "books.yml", "photo.svg"] {
            assert_eq!(page.file(file(name)), Err(FileError::AccessDenied));
            assert_eq!(page.source(file(name)).err(), Some(FileError::AccessDenied));
        }
    }

    #[test]
    fn a_title_never_stays_alone_at_the_end_of_a_page() {
        let mut profile: Profile =
            serde_json::from_str(include_str!("../../../fixtures/people/alicia-mendoza.json"))
                .expect("an invented person");
        // Each turn moves the rest of the page down by one line, so each title comes to the end once.
        let model = profile.entries[0].facts[0].clone();
        profile.entries[0].facts.clear();
        let mut ends = 0;
        for number in 0..45 {
            let mut fact = model.clone();
            fact.id = format!("line-{number}");
            fact.words = Words::one(Language::Es, "Una línea");
            profile.entries[0].facts.push(fact);
            let confirmed = profile.confirmed();
            let document = compose(&confirmed, &Content::all(&confirmed), Language::Es);
            let titles: Vec<&str> = document
                .sections
                .iter()
                .flat_map(|section| {
                    let entries = section.blocks.iter().filter_map(|block| match block {
                        crate::model::Block::Entry(entry) if !entry.points.is_empty() => {
                            Some([entry.title.as_str(), entry.under.as_str()])
                        }
                        _ => None,
                    });
                    entries.flatten().chain([section.heading.as_str()])
                })
                .collect();
            for design in Design::ALL {
                let laid_out = lay_out(&crate::model::Document {
                    design,
                    ..document.clone()
                })
                .expect("the pages");
                let (_, before) = laid_out.pages().split_last().expect("a page");
                for page in before {
                    let mut found = Vec::new();
                    lines(&page.frame, Point::zero(), &mut found);
                    let (_, last) = found.last().expect("a line");
                    let is_title = titles
                        .iter()
                        .any(|title| !title.is_empty() && last.starts_with(title));
                    assert!(!is_title, "{design:?}, {number} lines: {last}");
                    ends += 1;
                }
            }
        }
        assert!(ends > 60, "only {ends} pages ended");
    }
}
