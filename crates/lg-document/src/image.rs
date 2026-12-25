//! The pages as images for the screen, with the place of each fact.

use lg_core::profile::Id;
use serde::Serialize;
use typst::foundations::Value;
use typst::introspection::{MetadataElem, Tag};
use typst::layout::{Abs, Frame, FrameItem, Point};
use typst_svg::SvgOptions;

use crate::DocumentError;
use crate::model::Document;
use crate::page::lay_out;

/// One page. All sizes are in points, from the left and the top of the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Image {
    /// How wide it is.
    pub width: f64,
    /// How high it is.
    pub height: f64,
    /// The page as SVG. Its letters are shapes, so it needs no font.
    pub svg: String,
    /// Where the facts are, in the order of reading.
    pub places: Vec<Place>,
}

/// Where a fact, an entry or an introduction is on one page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    /// The name of what is there.
    pub source: Id,
    /// One area for each line of text.
    pub areas: Vec<Area>,
}

/// A part of the page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Area {
    /// The left side.
    pub x: f64,
    /// The top side.
    pub y: f64,
    /// How wide it is.
    pub width: f64,
    /// How high it is.
    pub height: f64,
}

/// Draws the pages of a document.
///
/// # Errors
///
/// Fails if Typst refuses the page.
pub fn draw(document: &Document) -> Result<Vec<Image>, DocumentError> {
    let laid_out = lay_out(document)?;
    // A text can go on in the next page.
    let mut source = None;
    Ok(laid_out
        .pages()
        .iter()
        .map(|page| {
            let mut places = Vec::new();
            find(&page.frame, Point::zero(), &mut source, &mut places);
            Image {
                width: page.frame.width().to_pt(),
                height: page.frame.height().to_pt(),
                svg: typst_svg::svg(page, &SvgOptions::default()),
                places,
            }
        })
        .collect())
}

/// Follows the marks that the page leaves before and after each text of the profile.
fn find(frame: &Frame, origin: Point, source: &mut Option<Id>, places: &mut Vec<Place>) {
    for (place, item) in frame.items() {
        let place = origin + *place;
        match item {
            FrameItem::Group(group) => find(&group.frame, place, source, places),
            FrameItem::Tag(Tag::Start(element, _)) => {
                if let Some(mark) = element.to_packed::<MetadataElem>() {
                    *source = match &mark.value {
                        Value::Str(name) => Some(name.to_string()),
                        _ => None,
                    };
                }
            }
            FrameItem::Text(text) => {
                if let Some(source) = source {
                    let metrics = text.font.metrics();
                    let top = place.y - metrics.ascender.at(text.size);
                    let bottom = place.y - metrics.descender.at(text.size);
                    add(places, source, place.x, top, text.width(), bottom - top);
                }
            }
            _ => {}
        }
    }
}

fn add(places: &mut Vec<Place>, source: &Id, x: Abs, y: Abs, width: Abs, height: Abs) {
    let area = Area {
        x: x.to_pt(),
        y: y.to_pt(),
        width: width.to_pt(),
        height: height.to_pt(),
    };
    let place = match places.iter_mut().position(|place| place.source == *source) {
        Some(index) => &mut places[index],
        None => {
            places.push(Place {
                source: source.clone(),
                areas: Vec::new(),
            });
            places.last_mut().expect("the place of now")
        }
    };
    match place.areas.last_mut() {
        // Two pieces of one line, for example a title and its dates.
        Some(last) if (last.y - area.y).abs() < last.height / 2.0 => {
            let right = (last.x + last.width).max(area.x + area.width);
            last.x = last.x.min(area.x);
            last.width = right - last.x;
        }
        _ => place.areas.push(area),
    }
}
