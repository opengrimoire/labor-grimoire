//! Pasted text and plain text files.

use crate::sheet::{Line, Sheet, Span, take_bullet, tidy};

/// Texts whose longest line is at least this long, and no longer than [`WIDEST`], can have broken paragraphs.
const NARROWEST: usize = 60;
/// Longer lines mean that nobody broke them.
const WIDEST: usize = 110;

/// Puts a text in lines.
pub(crate) fn read(text: &str) -> Sheet {
    let widest = text
        .lines()
        .map(|line| line.trim_end().chars().count())
        .max()
        .unwrap_or(0);
    let is_broken = (NARROWEST..=WIDEST).contains(&widest);
    let mut lines: Vec<Line> = Vec::new();
    let mut above = 2.0;
    let mut last_width = 0;
    for raw in text.lines() {
        let width = raw.trim_end().chars().count();
        let indent = raw
            .chars()
            .take_while(|letter| letter.is_whitespace())
            .count();
        let mut spans = vec![Span {
            text: mark_gaps(raw.trim()),
            bold: false,
            italic: false,
        }];
        tidy(&mut spans);
        let bullet = take_bullet(&mut spans);
        if spans.is_empty() {
            above += 1.0;
            continue;
        }
        let starts_small = spans[0].text.starts_with(char::is_lowercase);
        let goes_on =
            is_broken && above < 1.5 && !bullet && starts_small && last_width * 10 >= widest * 8;
        last_width = width;
        match lines.last_mut() {
            Some(last) if goes_on => {
                last.spans[0].text.push(' ');
                last.spans[0].text.push_str(&spans[0].text);
            }
            _ => {
                #[expect(clippy::cast_precision_loss, reason = "a line has few letters")]
                let x = indent as f32 * 5.0;
                lines.push(Line {
                    page: 0,
                    block: 0,
                    x,
                    size: 10.0,
                    above,
                    spans,
                    bullet,
                    heading: false,
                    furniture: false,
                });
            }
        }
        above = 1.0;
    }
    Sheet { lines }
}

/// Writes three spaces or more as a tab, because people use them to put a date at the right.
fn mark_gaps(text: &str) -> String {
    let mut marked = String::with_capacity(text.len());
    let mut spaces = 0;
    for letter in text.chars() {
        if letter == ' ' {
            spaces += 1;
            continue;
        }
        match spaces {
            0 => {}
            1 | 2 => marked.push(' '),
            _ => marked.push('\t'),
        }
        spaces = 0;
        marked.push(letter);
    }
    marked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_text_keeps_its_items_gaps_and_broken_lines() {
        let sheet = read(
            "Hotel Mirador      2020 - 2022\n\
             \n\
             - Checked in the guests of a hotel with 84 rooms, up to sixty\n  \
             arrivals in one day of the fair\n\
             - Closed the desk",
        );
        let found: Vec<(String, bool)> = sheet
            .lines
            .iter()
            .map(|line| (line.text(), line.bullet))
            .collect();
        assert_eq!(
            found,
            [
                ("Hotel Mirador\t2020 - 2022".to_owned(), false),
                (
                    "Checked in the guests of a hotel with 84 rooms, up to sixty arrivals in one day of the fair"
                        .to_owned(),
                    true
                ),
                ("Closed the desk".to_owned(), true),
            ]
        );
    }
}
