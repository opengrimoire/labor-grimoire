//! Letters of a PDF with their place and style.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use hayro_interpret::font::Glyph;
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::object::dict::keys::BASE_FONT;
use hayro_interpret::hayro_syntax::object::{Dict, Name};
use hayro_interpret::hayro_syntax::page::Resources;
use hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use hayro_interpret::{
    BlendMode, CacheKey, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterCache,
    InterpreterSettings, Paint, PathDrawMode, SoftMask, TransformExt, interpret_page,
};
use kurbo::{Affine, BezPath, Point, Rect};

use crate::layout::{Mark, Page, arrange};
use crate::sheet::Sheet;
use crate::{ImportError, stop};

/// The most pages of a CV. An academic one can be long.
const PAGES: usize = 40;
/// The most letters that are kept. A page full of text has about 6,000.
const LETTERS: usize = 400_000;
/// The width that is assumed for a letter whose font does not tell it, in thousandths of its size.
const USUAL_WIDTH: f32 = 500.0;

/// The longest time that the pages can take. A CV needs less than a second, also on a slow computer.
pub(crate) const LONGEST: Duration = Duration::from_secs(10);

/// Reads the text of a PDF until a moment. It has to run inside [`crate::guarded`].
pub(crate) fn read(bytes: &[u8], end: Instant) -> Result<Sheet, ImportError> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|error| match error {
        LoadPdfError::Decryption(_) => ImportError::Locked,
        LoadPdfError::Invalid => ImportError::Damaged,
    })?;
    if pdf.pages().len() > PAGES {
        return Err(ImportError::TooLong);
    }
    let cache = InterpreterCache::new();
    let mut pages = Vec::new();
    let mut letters = 0;
    for page in pdf.pages().iter() {
        let (width, height) = page.render_dimensions();
        let mut reader = Reader {
            styles: styles(page.resources()),
            letters,
            page: Page {
                height,
                marks: Vec::new(),
            },
            end,
        };
        let area = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let mut context = Context::new(
            page.initial_transform(true).to_kurbo(),
            area,
            &cache,
            pdf.xref(),
            InterpreterSettings::default(),
        );
        interpret_page(page, &mut context, &mut reader);
        letters = reader.letters;
        pages.push(reader.page);
    }
    if letters == 0 {
        return Err(ImportError::NoText);
    }
    Ok(arrange(&pages))
}

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
}

impl Style {
    fn of_name(name: &str) -> Self {
        let name = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        Self {
            bold: has(&["bold", "black", "heavy", "semibd"]),
            italic: has(&["italic", "oblique"]),
        }
    }
}

/// The style of each font of a page, from its name. The file of a font does not always tell it.
fn styles(resources: &Resources<'_>) -> HashMap<u128, Style> {
    let mut found = HashMap::new();
    let mut next = Some(resources);
    while let Some(resources) = next {
        for (name, _) in resources.fonts.entries() {
            if let Some(font) = resources.fonts.get::<Dict<'_>>(&name)
                && let Some(base) = font.get::<Name<'_>>(BASE_FONT)
            {
                found.insert(font.cache_key(), Style::of_name(base.as_str()));
            }
        }
        next = resources.parent();
    }
    found
}

struct Reader {
    styles: HashMap<u128, Style>,
    letters: usize,
    page: Page,
    end: Instant,
}

impl Reader {
    fn check_time(&self) {
        if Instant::now() > self.end {
            stop(ImportError::TooLong);
        }
    }

    fn style(&mut self, glyph: &Glyph<'_>) -> Style {
        let Glyph::Outline(outline) = glyph else {
            return Style::default();
        };
        *self
            .styles
            .entry(outline.font_cache_key())
            .or_insert_with(|| {
                outline.font_data().map_or_else(Style::default, |font| {
                    let named = Style::of_name(font.postscript_name.as_deref().unwrap_or_default());
                    Style {
                        bold: named.bold || font.weight.is_some_and(|weight| weight >= 600),
                        italic: named.italic || font.is_italic,
                    }
                })
            })
    }
}

impl Device<'_> for Reader {
    fn draw_glyph(
        &mut self,
        glyph: &Glyph<'_>,
        transform: Affine,
        glyph_transform: Affine,
        _: &Paint<'_>,
        _: &GlyphDrawMode,
    ) {
        self.check_time();
        // A sign that the file does not name cannot be read, so a file with only such signs has no text.
        let text = match glyph.as_unicode() {
            Some(BfString::Char(letter)) => letter.to_string(),
            Some(BfString::String(letters)) => letters,
            None => return,
        };
        self.letters += 1;
        if self.letters > LETTERS {
            stop(ImportError::TooLong);
        }
        let width = match glyph {
            Glyph::Outline(outline) => outline.advance_width().unwrap_or(USUAL_WIDTH),
            Glyph::Type3(_) => USUAL_WIDTH,
        };
        let whole = transform * glyph_transform;
        let start = whole * Point::ZERO;
        let end = whole * Point::new(f64::from(width), 0.0);
        let size = (whole * Point::new(0.0, 1000.0) - start).hypot();
        if !(start.is_finite() && end.is_finite() && size.is_finite()) || size <= 0.0 {
            return;
        }
        let style = self.style(glyph);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place on a page needs no more"
        )]
        self.page.marks.push(Mark {
            text,
            x: start.x.min(end.x) as f32,
            right: start.x.max(end.x) as f32,
            y: start.y as f32,
            size: size as f32,
            bold: style.bold,
            italic: style.italic,
        });
    }

    // The interpreter calls these for each form, also for one without text. A form can call others many times, so a
    // file of 2 KB can hold work for years.
    fn set_soft_mask(&mut self, _: Option<SoftMask<'_>>) {
        self.check_time();
    }
    fn set_blend_mode(&mut self, _: BlendMode) {
        self.check_time();
    }
    fn push_clip_path(&mut self, _: &ClipPath) {
        self.check_time();
    }
    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'_>, _: &PathDrawMode) {
        self.check_time();
    }
    fn draw_image(&mut self, _: Image<'_, '_>, _: Affine) {
        self.check_time();
    }
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode) {}
    fn pop_clip_path(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guarded;

    /// Writes a PDF with these objects, where the first one is the catalog.
    fn file(objects: &[String]) -> Vec<u8> {
        let mut bytes = b"%PDF-1.4\n".to_vec();
        let mut places = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            places.push(bytes.len());
            bytes.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
        }
        let table = bytes.len();
        let count = objects.len() + 1;
        bytes.extend(format!("xref\n0 {count}\n0000000000 65535 f \n").bytes());
        for place in places {
            bytes.extend(format!("{place:010} 00000 n \n").bytes());
        }
        bytes.extend(
            format!("trailer\n<</Size {count}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF").bytes(),
        );
        bytes
    }

    fn stream(keys: &str, content: &str) -> String {
        format!(
            "<<{keys}/Length {}>>\nstream\n{content}\nendstream",
            content.len()
        )
    }

    /// A page with some text, and forms that each call the next one ten times.
    fn page(text: &str, depth: usize) -> Vec<u8> {
        const FIRST_FORM: usize = 6;
        let call = "/X Do ".repeat(10);
        let mut objects = vec![
            "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
            format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources\
                 <</XObject<</X {FIRST_FORM} 0 R>>/Font<</F 5 0 R>>>>>>"
            ),
            stream("", &format!("BT /F 12 Tf 50 700 Td ({text}) Tj ET {call}")),
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_owned(),
        ];
        for level in 1..=depth {
            let next = format!(
                "/Type/XObject/Subtype/Form/BBox[0 0 612 792]/Resources<</XObject<</X {} 0 R>>>>",
                FIRST_FORM + level
            );
            objects.push(stream(&next, if level == depth { "0 0 m" } else { &call }));
        }
        file(&objects)
    }

    #[test]
    fn a_small_file_with_endless_work_is_stopped() {
        let read = |depth, longest| {
            guarded(|| super::read(&page("Hotel Mirador", depth), Instant::now() + longest))
        };
        let sheet = read(1, LONGEST).expect("a page with text");
        assert_eq!(sheet.lines[0].text(), "Hotel Mirador");
        let begun = Instant::now();
        assert_eq!(
            read(30, Duration::from_millis(100)),
            Err(ImportError::TooLong)
        );
        assert!(begun.elapsed() < LONGEST);
    }
}
