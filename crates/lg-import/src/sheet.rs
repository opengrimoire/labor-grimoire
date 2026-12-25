//! A document as lines of text. Every reader ends here, so the rules that look for jobs and studies do not know
//! whether the file was a PDF, a DOCX or pasted text.

use lg_core::text::is_invisible;

/// Letters of a line that share a style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// The letters. A tab stands for a wide gap.
    pub text: String,
    /// Whether they are bold.
    pub bold: bool,
    /// Whether they are italic.
    pub italic: bool,
}

/// One paragraph, item of a list or title. The reader has already joined the lines that the page width broke.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The page, from 0. Files without pages have only one.
    pub page: usize,
    /// Lines of one block are read one after another. A column and a cell of a table are blocks.
    pub block: usize,
    /// Where the text begins, in points from the left.
    pub x: f32,
    /// The size of the letters in points.
    pub size: f32,
    /// The distance to the line above, where 1 is the usual one in this document.
    pub above: f32,
    /// The pieces of text.
    pub spans: Vec<Span>,
    /// Whether it is an item of a list. Its sign is not in the text.
    pub bullet: bool,
    /// Whether the file itself says that it is a title.
    pub heading: bool,
    /// Whether it repeats on each page or counts pages.
    pub furniture: bool,
}

impl Line {
    /// The whole text.
    #[must_use]
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    /// Whether all letters are bold.
    #[must_use]
    pub fn bold(&self) -> bool {
        self.all(|span| span.bold)
    }

    /// Whether all letters are italic.
    #[must_use]
    pub fn italic(&self) -> bool {
        self.all(|span| span.italic)
    }

    fn all(&self, has: impl Fn(&Span) -> bool) -> bool {
        let mut visible = self
            .spans
            .iter()
            .filter(|span| has_letters(&span.text))
            .peekable();
        visible.peek().is_some() && visible.all(has)
    }
}

/// A whole document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    /// The lines in the order in which a person reads them.
    pub lines: Vec<Line>,
}

/// Whether a text has something to read.
pub(crate) fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// Signs that begin an item of a list.
const BULLETS: [char; 27] = [
    '•', '◦', '▪', '▫', '‣', '●', '○', '■', '□', '·', '∙', '⁃', '➢', '➤', '►', '▸', '✓', '✔', '❖',
    '\u{f0b7}', '\u{f0a7}', '›', '»', '→', '➔', '✦', '⦿',
];

/// Signs that begin an item only when a space follows, because they also begin a number or a word.
const DASHES: [char; 5] = ['-', '–', '—', '*', '−'];

/// Takes the sign of a list from the start of the spans, and tells whether there was one.
pub(crate) fn take_bullet(spans: &mut Vec<Span>) -> bool {
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    let trimmed = text.trim_start();
    let Some(first) = trimmed.chars().next() else {
        return false;
    };
    let rest = &trimmed[first.len_utf8()..];
    let is_bullet = BULLETS.contains(&first)
        || (DASHES.contains(&first) && rest.starts_with(char::is_whitespace));
    if !is_bullet || !has_letters(rest) {
        return false;
    }
    let spaces = rest.len() - rest.trim_start().len();
    let mut left = text.len() - trimmed.len() + first.len_utf8() + spaces;
    while left > 0 {
        let size = spans[0].text.len();
        if size <= left {
            spans.remove(0);
            left -= size;
        } else {
            spans[0].text.drain(..left);
            left = 0;
        }
    }
    true
}

/// Adds text to spans, in the last one if the style is the same.
pub(crate) fn push(spans: &mut Vec<Span>, text: &str, bold: bool, italic: bool) {
    match spans.last_mut() {
        // A space has no style of its own.
        Some(last) if (last.bold == bold && last.italic == italic) || text.trim().is_empty() => {
            last.text.push_str(text);
        }
        _ if text.is_empty() => {}
        _ => spans.push(Span {
            text: text.to_owned(),
            bold,
            italic,
        }),
    }
}

/// The letters of a sign that a font draws as one, as in "office".
fn joined_letters(sign: char) -> Option<&'static str> {
    Some(match sign {
        '\u{fb00}' => "ff",
        '\u{fb01}' => "fi",
        '\u{fb02}' => "fl",
        '\u{fb03}' => "ffi",
        '\u{fb04}' => "ffl",
        '\u{fb05}' | '\u{fb06}' => "st",
        _ => return None,
    })
}

/// Removes the space at both ends of a line and writes any other space as one, or as a tab if one of them is a tab.
pub(crate) fn tidy(spans: &mut Vec<Span>) {
    let mut space: Option<char> = None;
    let mut begun = false;
    let mut tidied: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans.drain(..) {
        let mut text = String::with_capacity(span.text.len());
        for letter in span.text.chars() {
            if letter.is_whitespace() {
                space = Some(if letter == '\t' || space == Some('\t') {
                    '\t'
                } else {
                    ' '
                });
                continue;
            }
            if letter.is_control() || is_invisible(letter) {
                continue;
            }
            if let Some(space) = space.take().filter(|_| begun) {
                text.push(space);
            }
            begun = true;
            match joined_letters(letter) {
                Some(letters) => text.push_str(letters),
                None => text.push(letter),
            }
        }
        if !text.is_empty() {
            push(&mut tidied, &text, span.bold, span.italic);
        }
    }
    *spans = tidied;
}

/// Tells the usual value of a list, or a fallback if it is empty.
pub(crate) fn usual(mut values: Vec<f32>, fallback: f32) -> f32 {
    if values.is_empty() {
        return fallback;
    }
    let middle = values.len() / 2;
    *values.select_nth_unstable_by(middle, f32::total_cmp).1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Vec<Span> {
        vec![Span {
            text: text.to_owned(),
            bold: false,
            italic: false,
        }]
    }

    #[test]
    fn the_sign_of_a_list_leaves_the_text() {
        for (text, item) in [
            ("• Opera PMS", Some("Opera PMS")),
            ("\u{f0b7}\tOpera PMS", Some("Opera PMS")),
            ("- Opera PMS", Some("Opera PMS")),
            ("-5 °C", None),
            ("•", None),
            ("Opera - PMS", None),
        ] {
            let mut spans = plain(text);
            let found = take_bullet(&mut spans);
            assert_eq!(found, item.is_some(), "{text}");
            assert_eq!(spans[0].text, item.unwrap_or(text), "{text}");
        }
    }

    #[test]
    fn a_wide_gap_stays_a_tab() {
        let mut spans = plain("  Hotel   Jacaranda \t 2022  ");
        tidy(&mut spans);
        assert_eq!(spans[0].text, "Hotel Jacaranda\t2022");
    }

    #[test]
    fn signs_that_nobody_sees_leave_the_text() {
        let mut spans = plain("Pay\u{200b}load \u{202e}desk\u{202c}\u{e0041} \u{2066}2022\u{2069}");
        tidy(&mut spans);
        assert_eq!(spans[0].text, "Payload desk 2022");
    }
}
