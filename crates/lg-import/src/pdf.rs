//! Letters of a PDF with their place and style.

use std::collections::HashMap;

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

use crate::ImportError;
use crate::layout::{Mark, Page, arrange};
use crate::sheet::Sheet;

/// The most pages of a CV. An academic one can be long.
const PAGES: usize = 40;
/// The most letters that are kept. A page full of text has about 6,000.
const LETTERS: usize = 400_000;
/// The width that is assumed for a letter whose font does not tell it, in thousandths of its size.
const USUAL_WIDTH: f32 = 500.0;

/// Reads the text of a PDF.
pub(crate) fn read(bytes: &[u8]) -> Result<Sheet, ImportError> {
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
        if letters > LETTERS {
            return Err(ImportError::TooLong);
        }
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
}

impl Reader {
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
        self.letters += 1;
        if self.letters > LETTERS {
            return;
        }
        let text = match glyph.as_unicode() {
            Some(BfString::Char(letter)) => letter.to_string(),
            Some(BfString::String(letters)) => letters,
            None => return,
        };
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

    fn set_soft_mask(&mut self, _: Option<SoftMask<'_>>) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'_>, _: &PathDrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode) {}
    fn draw_image(&mut self, _: Image<'_, '_>, _: Affine) {}
    fn pop_clip_path(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
