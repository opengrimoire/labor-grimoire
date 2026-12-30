//! The job of a page that is not of a known system.

use lg_core::language::Language;
use lg_core::text::comparable;

use crate::Posting;
use crate::data;
use crate::html::{self, ENOUGH};
use crate::net::Fresh;
use crate::words::short;

/// The fewest letters of a posting when the data of the page says that it is one. Small companies write short ones.
const SHORTEST: usize = 80;

/// Titles of a page that a site shows in place of the job.
const CLOSED: [&str; 8] = [
    "just a moment",
    "attention required",
    "access denied",
    "are you a robot",
    "un momento",
    "acceso denegado",
    "verifying you are human",
    "security check",
];

/// Letters and numbers only, to compare two texts that a page writes in two ways.
fn letters(text: &str) -> String {
    comparable(text)
        .chars()
        .filter(|sign| sign.is_alphanumeric())
        .collect()
}

/// Reads the job of a page. Nothing when the page has no job that the app can read, and the person has to paste its
/// text.
pub(crate) fn read(fresh: &Fresh) -> Option<Posting> {
    let page = html::page(&html::letters(&fresh.bytes, fresh.charset.as_deref())?)?;
    let heading = short(&page.heading);
    let plain = comparable(&heading);
    if page.asks_password || CLOSED.iter().any(|title| plain.starts_with(title)) {
        return None;
    }
    let language = match page
        .language
        .get(..2)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("es") => Language::Es,
        Some("en") => Language::En,
        _ => Language::of([page.text.clone()]),
    };
    // The data is better than the text, but only when it speaks about the job that a person sees. A page that a program
    // draws has no text here, so then its data is all that there is.
    if let Some(mut posting) = data::read(&page.data, language) {
        let title = letters(&posting.title);
        let is_drawn_later = letters(&page.text).chars().count() < ENOUGH;
        let is_seen = letters(&page.text).contains(&title) || letters(&heading).contains(&title);
        if !title.is_empty() && (is_seen || is_drawn_later) {
            let whole = html::text(&posting.text);
            let length = whole.chars().count();
            // Some pages only have the start of the posting in their data.
            let is_whole = length >= ENOUGH && length * 2 >= page.text.chars().count();
            posting.text = if is_whole || is_drawn_later {
                whole
            } else {
                page.text
            };
            return is_enough(&posting, SHORTEST).then_some(posting);
        }
    }
    let posting = Posting {
        title: heading,
        text: page.text,
        ..Posting::default()
    };
    is_enough(&posting, ENOUGH).then_some(posting)
}

fn is_enough(posting: &Posting, least: usize) -> bool {
    posting.text.chars().count() >= least
}
