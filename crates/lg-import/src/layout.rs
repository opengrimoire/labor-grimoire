//! From letters with a position to lines in reading order. A PDF does not say what a line, a paragraph or a column is.

use crate::dates::{self, Period};
use crate::details::is_detail;
use crate::draft::is_place;
use crate::sheet::{Line, Sheet, Span, has_letters, push, take_bullet, tidy, usual};
use lg_core::language::Language;
use lg_core::profile::End;
use lg_core::text::plain;

/// Two letters are on the same line if their base lines differ by less than this part of their size.
const SAME_LINE: f32 = 0.3;
/// A gap wider than this part of the size separates two pieces of a line.
const WIDE_GAP: f32 = 1.5;
/// A gap wider than this is a space, in a file that does not write its spaces.
const SPACE: f32 = 0.18;
/// The same, in a file that writes them. Only a jump to another place is wider.
const SPACE_IF_WRITTEN: f32 = 0.6;
/// A column needs lines on both sides of the gutter.
const LINES_OF_COLUMN: usize = 3;
/// Left edges closer than this, in points, are the same edge.
const SAME_EDGE: f32 = 2.0;
/// A column with less than this many times the size of its letters holds lists more often than paragraphs.
const NARROW: f32 = 20.0;
/// Two rows of a paragraph are not farther apart than this many times the usual step.
const SAME_PARAGRAPH: f32 = 1.25;
/// A block with fewer items than this can be a paragraph with some names in it.
const ITEMS_OF_LIST: usize = 3;

/// One letter, or a few that the font draws as one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub text: String,
    pub x: f32,
    pub right: f32,
    /// The base line, from the top of the page.
    pub y: f32,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

/// The letters of one page, in the order in which the file draws them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Page {
    pub height: f32,
    pub marks: Vec<Mark>,
}

/// Letters without a wide gap between them.
#[derive(Clone, Debug)]
struct Piece {
    spans: Vec<Span>,
    x: f32,
    right: f32,
    y: f32,
    size: f32,
}

impl Piece {
    fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

/// A line as the page shows it, before paragraphs are joined.
#[derive(Clone, Debug)]
struct Row {
    page: usize,
    spans: Vec<Span>,
    x: f32,
    /// Where the text begins after the sign of a list.
    text_x: f32,
    right: f32,
    y: f32,
    size: f32,
    bullet: bool,
    furniture: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Whole,
    Left,
    Right,
}

struct Region {
    page: usize,
    side: Side,
    pieces: Vec<Piece>,
}

/// Puts the letters of all pages in lines, in the order in which a person reads them.
pub(crate) fn arrange(pages: &[Page]) -> Sheet {
    let written = writes_spaces(pages);
    let mut regions: Vec<Region> = Vec::new();
    let mut gutter = None;
    for (number, page) in pages.iter().enumerate() {
        let pieces = pieces(&page.marks, written);
        regions.extend(split(number, pieces, &mut gutter));
    }
    let mut flows = in_reading_order(regions);
    mark_furniture(&mut flows, pages);
    let words = known_words(&flows);
    let mut lines = Vec::new();
    for (block, rows) in flows.into_iter().enumerate() {
        lines.extend(paragraphs(block, rows, &words));
    }
    Sheet { lines }
}

fn writes_spaces(pages: &[Page]) -> bool {
    let marks = pages.iter().flat_map(|page| &page.marks);
    let (spaces, letters) = marks.fold((0_usize, 0_usize), |(spaces, letters), mark| {
        if mark.text.trim().is_empty() {
            (spaces + 1, letters)
        } else {
            (spaces, letters + 1)
        }
    });
    spaces * 20 > letters
}

/// Joins letters into pieces, in the order of the file.
fn pieces(marks: &[Mark], written: bool) -> Vec<Piece> {
    let space = if written { SPACE_IF_WRITTEN } else { SPACE };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut last: Option<&Mark> = None;
    for mark in marks {
        // Some programs draw a letter twice to make it bold.
        if last.is_some_and(|last| {
            last.text == mark.text
                && (last.x - mark.x).abs() < mark.size * 0.1
                && (last.y - mark.y).abs() < mark.size * 0.1
        }) {
            continue;
        }
        let follows = pieces.last_mut().filter(|piece| {
            let size = piece.size.max(mark.size);
            (piece.y - mark.y).abs() < size * SAME_LINE
                && mark.x - piece.right < size * WIDE_GAP
                && mark.x - piece.right > -size * 0.5
        });
        if let Some(piece) = follows {
            if mark.x - piece.right > piece.size.max(mark.size) * space {
                push(&mut piece.spans, " ", mark.bold, mark.italic);
            }
            push(&mut piece.spans, &mark.text, mark.bold, mark.italic);
            piece.right = piece.right.max(mark.right);
            if !mark.text.trim().is_empty() {
                piece.size = piece.size.max(mark.size);
            }
        } else if !mark.text.trim().is_empty() {
            pieces.push(Piece {
                spans: vec![Span {
                    text: mark.text.clone(),
                    bold: mark.bold,
                    italic: mark.italic,
                }],
                x: mark.x,
                right: mark.right,
                y: mark.y,
                size: mark.size,
            });
        }
        last = Some(mark);
    }
    pieces
}

/// Splits the pieces of a page into columns. The gutter of the page before is tried again, because the last page of a
/// document often has few lines.
fn split(page: usize, mut pieces: Vec<Piece>, gutter: &mut Option<f32>) -> Vec<Region> {
    pieces.sort_by(|one, other| one.y.total_cmp(&other.y).then(one.x.total_cmp(&other.x)));
    let whole = |pieces: Vec<Piece>| Region {
        page,
        side: Side::Whole,
        pieces,
    };
    let found = find_gutter(&pieces).or_else(|| {
        let x = (*gutter)?;
        let range = free_range(&pieces, x);
        let is_whole_page = range.len() == pieces.len();
        (range.start == 0 && (is_whole_page || range.len() >= LINES_OF_COLUMN))
            .then_some((x, range))
    });
    let Some((x, range)) = found else {
        *gutter = None;
        return vec![whole(pieces)];
    };
    // Lines of the whole width end the columns, and the next page does not go on with them.
    *gutter = (range.end == pieces.len()).then_some(x);
    let below = pieces.split_off(range.end);
    let middle = pieces.split_off(range.start);
    let (left, right): (Vec<Piece>, Vec<Piece>) =
        middle.into_iter().partition(|piece| piece.x < x - 1.0);
    let mut regions = vec![whole(pieces)];
    regions.push(Region {
        page,
        side: Side::Left,
        pieces: left,
    });
    regions.push(Region {
        page,
        side: Side::Right,
        pieces: right,
    });
    regions.push(whole(below));
    regions.retain(|region| !region.pieces.is_empty());
    regions
}

/// The longest run of pieces that no piece crosses at `x`. The pieces are in order from the top.
fn free_range(pieces: &[Piece], x: f32) -> std::ops::Range<usize> {
    let mut best = 0..0;
    let mut start = 0;
    for (index, piece) in pieces.iter().enumerate() {
        if piece.x < x - 1.0 && piece.right > x + 1.0 {
            // A line that crosses ends the run before its first piece.
            start = index + 1;
        } else if index + 1 - start > best.len() {
            best = start..index + 1;
        }
    }
    best
}

fn find_gutter(pieces: &[Piece]) -> Option<(f32, std::ops::Range<usize>)> {
    let mut edges: Vec<f32> = pieces.iter().map(|piece| piece.x).collect();
    edges.sort_by(f32::total_cmp);
    edges.dedup_by(|next, kept| *next - *kept < SAME_EDGE);
    let mut best: Option<(f32, std::ops::Range<usize>, usize)> = None;
    for x in edges {
        let range = free_range(pieces, x);
        let run = &pieces[range.clone()];
        let (left, right): (Vec<&Piece>, Vec<&Piece>) =
            run.iter().partition(|piece| piece.x < x - 1.0);
        let on_edge = right.iter().filter(|piece| piece.x - x < SAME_EDGE).count();
        if on_edge < LINES_OF_COLUMN || !is_column(&left) || !is_column(&right) {
            continue;
        }
        let points = rows_of(&left).min(rows_of(&right));
        if best.as_ref().is_none_or(|(_, _, most)| points > *most) {
            best = Some((x, range, points));
        }
    }
    best.map(|(x, range, _)| (x, range))
}

fn rows_of(pieces: &[&Piece]) -> usize {
    let mut rows = 0;
    let mut last = f32::MIN;
    for piece in pieces {
        if piece.y - last > piece.size * SAME_LINE {
            rows += 1;
            last = piece.y;
        }
    }
    rows
}

/// Whether the pieces read as a text of their own, and are not the dates and places beside the jobs or the signs of a
/// list.
fn is_column(pieces: &[&Piece]) -> bool {
    if rows_of(pieces) < LINES_OF_COLUMN {
        return false;
    }
    let texts: Vec<String> = pieces.iter().map(|piece| piece.text()).collect();
    let is_note = |text: &&String| {
        !text.chars().any(char::is_alphabetic)
            || is_place(text, "")
            || [Language::Es, Language::En].iter().any(|language| {
                dates::find(text, *language).is_some_and(|period| period.at.len() * 2 > text.len())
            })
    };
    texts.iter().filter(is_note).count() * 2 < texts.len()
}

/// Joins the regions of all pages. A column that goes on in the next page is read to its end before the other one.
fn in_reading_order(regions: Vec<Region>) -> Vec<Vec<Row>> {
    let mut flows: Vec<(Side, Vec<Row>)> = Vec::new();
    for region in regions {
        let side = region.side;
        let rows = rows(region);
        let open = match side {
            Side::Whole => flows
                .len()
                .checked_sub(1)
                .filter(|last| flows[*last].0 == Side::Whole),
            // The columns of the page before are the last two flows, and a line of the whole width ends both.
            Side::Left | Side::Right => (flows.len().saturating_sub(2)..flows.len())
                .rev()
                .take_while(|index| flows[*index].0 != Side::Whole)
                .find(|index| flows[*index].0 == side),
        };
        match open {
            Some(index) => flows[index].1.extend(rows),
            None => flows.push((side, rows)),
        }
    }
    flows.into_iter().map(|(_, rows)| rows).collect()
}

/// Joins the pieces of a region that share a base line.
fn rows(region: Region) -> Vec<Row> {
    let mut lines: Vec<Vec<Piece>> = Vec::new();
    for piece in region.pieces {
        match lines.last_mut() {
            Some(line)
                if (line[0].y - piece.y).abs() < line[0].size.max(piece.size) * SAME_LINE =>
            {
                line.push(piece);
            }
            _ => lines.push(vec![piece]),
        }
    }
    let mut rows = Vec::with_capacity(lines.len());
    for mut line in lines {
        line.sort_by(|one, other| one.x.total_cmp(&other.x));
        let mut spans: Vec<Span> = Vec::new();
        let mut right = line[0].x;
        let mut text_x = line[0].x;
        let size = line.iter().map(|piece| piece.size).fold(0.0, f32::max);
        for (index, piece) in line.iter().enumerate() {
            if index > 0 {
                let gap = if piece.x - right > size * WIDE_GAP {
                    "\t"
                } else {
                    " "
                };
                push(&mut spans, gap, false, false);
            }
            if index == 1 && !has_letters(&line[0].text()) {
                text_x = piece.x;
            }
            for span in &piece.spans {
                push(&mut spans, &span.text, span.bold, span.italic);
            }
            right = right.max(piece.right);
        }
        tidy(&mut spans);
        if spans.is_empty() {
            continue;
        }
        // The dash of a period in two rows is not the sign of a list.
        let is_rest = rows
            .last()
            .is_some_and(|last: &Row| closes(&text_of(&last.spans), &text_of(&spans)));
        let bullet = !is_rest && take_bullet(&mut spans);
        rows.push(Row {
            page: region.page,
            spans,
            x: line[0].x,
            text_x,
            right,
            y: line[0].y,
            size,
            bullet,
            furniture: false,
        });
    }
    rows
}

/// The text without its numbers, to see that "Page 1 of 2" and "Page 2 of 2" are the same line.
fn without_numbers(row: &Row) -> String {
    row.spans
        .iter()
        .flat_map(|span| span.text.chars())
        .filter(|letter| !letter.is_ascii_digit())
        .collect()
}

/// The text before the number of its own page, as in "Rosa Tamez, page 2".
fn before_page_number(text: &str, page: usize) -> Option<String> {
    let text = plain(text);
    let before = text.strip_suffix(&page.to_string())?.trim_end();
    let before = ["pagina", "page", "pag."]
        .iter()
        .find_map(|word| before.strip_suffix(word))?;
    let name = before.trim_end_matches(|sign: char| !sign.is_alphanumeric());
    (!name.is_empty()).then(|| name.to_owned())
}

/// Finds the lines that the top or bottom of each page repeats, and the page numbers. The first copy at the top of the
/// first page is content, because many templates have the name and the contact details there.
fn mark_furniture(flows: &mut [Vec<Row>], pages: &[Page]) {
    let edge = |row: &Row| {
        let height = pages.get(row.page).map_or(0.0, |page| page.height);
        row.y < height * 0.08 || row.y > height * 0.92
    };
    let outer: Vec<(usize, f32, String)> = flows
        .iter()
        .flatten()
        .filter(|row| edge(row))
        .map(|row| (row.page, row.y, without_numbers(row)))
        .collect();
    let first_page: Vec<String> = flows
        .iter()
        .flatten()
        .filter(|row| row.page == 0)
        .map(|row| text_of(&row.spans))
        .collect();
    let mut tops: Vec<f32> = vec![f32::MAX; pages.len()];
    for row in flows.iter().flatten() {
        if let Some(top) = tops.get_mut(row.page) {
            *top = top.min(row.y);
        }
    }
    for row in flows.iter_mut().flatten() {
        let text = without_numbers(row);
        // The name of the person with the number of the page, above everything else.
        let is_header = row.page > 0
            && tops
                .get(row.page)
                .is_some_and(|top| (row.y - top).abs() < SAME_EDGE)
            && text.len() < text_of(&row.spans).len()
            && first_page.iter().any(|other| other.trim() == text.trim())
            || before_page_number(&text_of(&row.spans), row.page + 1)
                .is_some_and(|name| first_page.iter().any(|other| plain(other.trim()) == name));
        if !edge(row) {
            row.furniture = is_header;
            continue;
        }
        let words = plain(&text);
        let counts = !begins_with_period(&row.spans)
            && words
                .split(|letter: char| !letter.is_alphabetic())
                .all(|word| matches!(word, "" | "page" | "pagina" | "pag" | "of" | "de"));
        let repeats = outer.iter().any(|(page, y, other)| {
            *page != row.page && (*y - row.y).abs() < SAME_EDGE && *other == text
        });
        let is_first_copy =
            row.page == 0 && pages.first().is_some_and(|page| row.y < page.height / 2.0);
        row.furniture = counts || is_header || (repeats && !is_first_copy);
    }
}

/// The words of the document, to know whether a word that a line breaks has a hyphen of its own.
fn known_words(flows: &[Vec<Row>]) -> std::collections::HashSet<String> {
    flows
        .iter()
        .flatten()
        .flat_map(|row| {
            let text: String = row.spans.iter().map(|span| span.text.as_str()).collect();
            let words: Vec<String> =
                text.split_whitespace()
                    .map(|word| {
                        plain(word.trim_matches(|letter: char| {
                            !letter.is_alphanumeric() && letter != '-'
                        }))
                    })
                    .collect();
            words
        })
        .collect()
}

/// Joins the rows that the width of the page broke.
fn paragraphs(
    block: usize,
    rows: Vec<Row>,
    words: &std::collections::HashSet<String>,
) -> Vec<Line> {
    let steps: Vec<f32> = rows
        .windows(2)
        .filter(|pair| pair[0].page == pair[1].page && pair[1].y > pair[0].y)
        .map(|pair| (pair[1].y - pair[0].y) / pair[1].size)
        .collect();
    let usual_step = usual(steps, 1.3).clamp(1.0, 1.8);
    let edge = |page: usize| {
        rows.iter()
            .filter(|row| row.page == page)
            .map(|row| row.right)
            .fold(0.0, f32::max)
    };
    let edges: Vec<f32> = rows.iter().map(|row| edge(row.page)).collect();
    let list = list_without_signs(&rows, usual_step);
    let mut lines: Vec<Line> = Vec::new();
    let mut last: Option<usize> = None;
    let mut text_x = 0.0;
    let mut wrapped = false;
    for (index, row) in rows.iter().enumerate() {
        let above = last.map_or(2.0, |last| {
            let last = &rows[last];
            if last.page == row.page {
                (row.y - last.y) / row.size / usual_step
            } else {
                1.0
            }
        });
        let open = lines.iter_mut().rev().find(|line| !line.furniture);
        let in_item = open.as_ref().is_some_and(|line| line.bullet);
        let is_prose = wrapped
            && open
                .as_ref()
                .is_some_and(|line| line.text().contains(['.', ',']));
        let goes_on = !row.furniture
            && last.is_some_and(|last| {
                let last = &rows[last];
                let is_rest = above <= SAME_PARAGRAPH
                    && !row.bullet
                    && (row.size - last.size).abs() <= 0.5
                    && closes(&text_of(&last.spans), &text_of(&row.spans));
                is_rest
                    || (!(!in_item && list.is_some_and(|end| end.separates(last, row)))
                        && continues(last, row, text_x, above, edges[index - 1], is_prose))
            });
        // In a list where each line begins with its date, a date begins the next one. A period with its end is the
        // header of what the next row begins to tell.
        let is_next = |line: &Line| {
            (begins_with_date(&row.spans) && begins_with_date(&line.spans))
                || (!wrapped
                    && begins_with_period(&line.spans)
                    && last.is_some_and(|last| begins_item(&rows[last], row)))
        };
        if goes_on && let Some(line) = open.filter(|line| !is_next(line)) {
            join(&mut line.spans, &row.spans, words);
            wrapped = true;
        } else {
            wrapped = wrapped && row.furniture;
            lines.push(Line {
                page: row.page,
                block,
                x: row.x,
                size: row.size,
                above,
                spans: row.spans.clone(),
                bullet: row.bullet,
                heading: false,
                furniture: row.furniture,
            });
            if !row.furniture {
                text_x = row.text_x;
            }
        }
        if !row.furniture {
            last = Some(index);
        }
    }
    lines
}

fn text_of(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

fn first_period(spans: &[Span]) -> Option<Period> {
    let text = text_of(spans);
    [Language::Es, Language::En]
        .iter()
        .find_map(|language| dates::find(&text, *language).filter(|period| period.at.start == 0))
}

fn begins_with_date(spans: &[Span]) -> bool {
    first_period(spans).is_some()
}

fn begins_with_period(spans: &[Span]) -> bool {
    first_period(spans).is_some_and(|period| period.end != End::Unknown)
}

/// Whether a row ends with a period that stands apart at the edge, as the header of a job does. The page has no more of
/// it, also when the period reaches the edge where the rows of a paragraph end.
fn ends_with_period(spans: &[Span]) -> bool {
    let text = text_of(spans);
    let Some((_, end)) = text.rsplit_once('\t') else {
        return false;
    };
    let end = end.trim();
    [Language::Es, Language::En]
        .iter()
        .filter_map(|language| dates::find(end, *language))
        .any(|period| period.at == (0..end.len()))
}

/// Words that never end a sentence or an item of a list.
const JOINING_WORDS: [&str; 45] = [
    "a", "al", "ante", "bajo", "con", "de", "del", "desde", "e", "el", "en", "entre", "hasta",
    "la", "las", "los", "o", "para", "por", "que", "sin", "sobre", "su", "sus", "u", "un", "una",
    "y", "an", "and", "as", "at", "by", "for", "from", "in", "into", "its", "of", "on", "or",
    "the", "their", "to", "with",
];

/// Whether the text of a row cannot end there.
fn asks_for_more(row: &Row) -> bool {
    let word = row
        .spans
        .last()
        .and_then(|span| span.text.split_whitespace().next_back())
        .unwrap_or_default();
    word.ends_with([',', '-', '/', '&', '(', ':']) || JOINING_WORDS.contains(&word)
}

/// Whether a row begins as an item of a list does, after a row that did not end a sentence.
fn begins_item(last: &Row, row: &Row) -> bool {
    text_of(&row.spans).starts_with(char::is_uppercase) && !asks_for_more(last)
}

/// How the items of a list without signs end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ItemEnd {
    /// With the year of a certificate, for example.
    Number,
    Any,
}

impl ItemEnd {
    /// Whether the item ends in `last` and `row` begins the next one. "CFDI" or "HIPAA" can begin any row.
    fn separates(self, last: &Row, row: &Row) -> bool {
        let text = text_of(&row.spans);
        let first = text.split_whitespace().next().unwrap_or_default();
        let is_acronym = first.chars().count() > 1 && !first.contains(char::is_lowercase);
        let ends =
            self == Self::Any || text_of(&last.spans).ends_with(|sign: char| sign.is_ascii_digit());
        ends && begins_item(last, row) && !is_acronym
    }
}

/// Finds a list that has no signs: most of its rows begin with a capital letter below a row that has no final period.
/// In a paragraph most rows begin with a small letter, and items that are sentences end with a period.
fn list_without_signs(rows: &[Row], usual_step: f32) -> Option<ItemEnd> {
    let (mut items, mut others, mut numbers) = (0, 0, 0);
    for pair in rows.windows(2) {
        let (last, row) = (&pair[0], &pair[1]);
        let is_near =
            last.page == row.page && (row.y - last.y) / row.size / usual_step <= SAME_PARAGRAPH;
        if !is_near || last.bullet || row.bullet || (row.size - last.size).abs() > 0.5 {
            continue;
        }
        let before = text_of(&last.spans);
        if before.ends_with(['.', '!', '?']) || text_of(&row.spans).starts_with(char::is_lowercase)
        {
            others += 1;
        } else if begins_item(last, row) {
            items += 1;
            numbers += usize::from(before.ends_with(|sign: char| sign.is_ascii_digit()));
        }
    }
    let end = if numbers * 2 >= items {
        ItemEnd::Number
    } else {
        ItemEnd::Any
    };
    (items >= ITEMS_OF_LIST && items > others).then_some(end)
}

/// Whether a row closes the parenthesis that the row before opened.
fn closes(before: &str, after: &str) -> bool {
    let is_open = before
        .rfind('(')
        .is_some_and(|open| !before[open..].contains(')'));
    let is_closed = after
        .find(')')
        .is_some_and(|close| !after[..close].contains('('));
    is_open && is_closed
}

/// Whether a row is the rest of the paragraph of the row before. `is_prose` tells that this paragraph already has more
/// than one row and reads as sentences.
fn continues(last: &Row, row: &Row, text_x: f32, above: f32, edge: f32, is_prose: bool) -> bool {
    let style = |spans: &[Span], end: bool| {
        let span = if end { spans.last() } else { spans.first() };
        span.map(|span| (span.bold, span.italic))
    };
    if row.bullet
        || (row.size - last.size).abs() > 0.5
        || above > SAME_PARAGRAPH
        || style(&last.spans, true) != style(&row.spans, false)
        || row.spans.iter().any(|span| span.text.contains('\t'))
        || ends_with_period(&last.spans)
        || is_detail(text_of(&last.spans).trim())
        || is_detail(text_of(&row.spans).trim())
    {
        return false;
    }
    let hangs = text_x > last.x + 1.0 || last.bullet;
    // Below the text of an item, and not below its sign.
    if last.bullet && row.x > last.x + last.size * 0.4 {
        return true;
    }
    let aligned =
        (row.x - last.x).abs() < SAME_EDGE || (hangs && (row.x - text_x).abs() < SAME_EDGE);
    let first = row
        .spans
        .first()
        .and_then(|span| span.text.split_whitespace().next())
        .unwrap_or_default();
    // In a narrow column the longest item of a list reaches the edge too, and the next item begins as a name does.
    if !is_prose && !last.bullet && edge - last.x < row.size * NARROW && begins_item(last, row) {
        return false;
    }
    // The first word would not have fitted in the row above.
    let needed = (width(first) + SMALL_LETTER) * row.size;
    aligned && last.right + needed > edge
}

/// How wide a small letter and a capital are, as a part of their size.
const SMALL_LETTER: f32 = 0.5;
const CAPITAL: f32 = 0.65;

/// About how wide a word is, as a part of the size of its letters.
fn width(word: &str) -> f32 {
    word.chars()
        .map(|letter| {
            if letter.is_uppercase() {
                CAPITAL
            } else {
                SMALL_LETTER
            }
        })
        .sum()
}

/// Adds a row to a paragraph, without the hyphen that only the end of the line needed.
fn join(spans: &mut Vec<Span>, row: &[Span], words: &std::collections::HashSet<String>) {
    let next = row.first().map_or("", |span| span.text.as_str());
    let next_word = next.split_whitespace().next().unwrap_or_default();
    let starts_small = next.starts_with(char::is_lowercase);
    if let Some(last) = spans.last_mut() {
        let word = last
            .text
            .split_whitespace()
            .next_back()
            .unwrap_or_default()
            .to_owned();
        if let Some(before) = word
            .strip_suffix(['-', '\u{ad}', '‐'])
            .filter(|before| starts_small && before.ends_with(char::is_alphabetic))
        {
            let whole = plain(next_word.trim_end_matches(|letter: char| !letter.is_alphanumeric()));
            if !words.contains(&format!("{}-{whole}", plain(before))) {
                let hyphen = word.len() - before.len();
                last.text.truncate(last.text.len() - hyphen);
            }
        } else if !word.ends_with(['-', '/']) || word.len() == 1 {
            last.text.push(' ');
        }
    }
    for span in row {
        push(spans, &span.text, span.bold, span.italic);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a text with letters of half their size, and with written spaces.
    fn write(page: &mut Page, x: f32, y: f32, text: &str) {
        let size = 10.0;
        let mut at = x;
        for letter in text.chars() {
            page.marks.push(Mark {
                text: letter.to_string(),
                x: at,
                right: at + size * 0.5,
                y,
                size,
                bold: false,
                italic: false,
            });
            at += size * 0.5;
        }
    }

    fn page() -> Page {
        Page {
            height: 800.0,
            marks: Vec::new(),
        }
    }

    fn texts(sheet: &Sheet) -> Vec<String> {
        sheet.lines.iter().map(Line::text).collect()
    }

    #[test]
    fn two_columns_are_read_one_after_the_other() {
        let mut page = page();
        for (index, (left, right)) in [
            ("Contact", "Work experience"),
            ("555 0118 is my phone", "Hotel Jacaranda, front desk"),
            ("Skills", "Checked in guests at night"),
            ("Opera PMS", "Closed the cash desk"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 100.0 + 30.0 * index as f32;
            write(&mut page, 300.0, y, right);
            write(&mut page, 40.0, y, left);
        }
        assert_eq!(
            texts(&arrange(&[page])),
            [
                "Contact",
                "555 0118 is my phone",
                "Skills",
                "Opera PMS",
                "Work experience",
                "Hotel Jacaranda, front desk",
                "Checked in guests at night",
                "Closed the cash desk",
            ]
        );
    }

    /// Two columns of four lines each.
    fn columns() -> Page {
        let mut page = page();
        for (index, (left, right)) in [
            ("Contact", "Work experience"),
            ("555 0118 is my phone", "Hotel Jacaranda, front desk"),
            ("Skills", "Checked in guests at night"),
            ("Opera PMS", "Closed the cash desk"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 100.0 + 30.0 * index as f32;
            write(&mut page, 300.0, y, right);
            write(&mut page, 40.0, y, left);
        }
        page
    }

    #[test]
    fn the_columns_go_on_in_the_next_page() {
        let mut next = page();
        write(&mut next, 300.0, 100.0, "Trained two new clerks");
        write(&mut next, 40.0, 100.0, "Native Spanish");
        write(&mut next, 40.0, 130.0, "Basic English");
        let texts = texts(&arrange(&[columns(), next]));
        assert_eq!(
            texts[3..7],
            [
                "Opera PMS",
                "Native Spanish",
                "Basic English",
                "Work experience"
            ]
        );
        assert_eq!(
            texts[9..],
            ["Closed the cash desk", "Trained two new clerks"]
        );
    }

    #[test]
    fn a_name_with_the_number_of_its_page_is_not_content() {
        let mut first = page();
        write(&mut first, 40.0, 100.0, "Rosa Tamez");
        write(&mut first, 40.0, 140.0, "Closed the desk of the hotel");
        write(&mut first, 40.0, 400.0, "Rosa Tamez, page 1");
        let mut second = page();
        write(&mut second, 40.0, 100.0, "Trained two new clerks");
        write(&mut second, 40.0, 300.0, "Rosa Tamez, page 2");
        let sheet = arrange(&[first, second]);
        let furniture: Vec<String> = sheet
            .lines
            .iter()
            .filter(|line| line.furniture)
            .map(Line::text)
            .collect();
        assert_eq!(furniture, ["Rosa Tamez, page 1", "Rosa Tamez, page 2"]);
    }

    #[test]
    fn dates_beside_the_jobs_are_not_a_column() {
        let mut page = page();
        for (index, (dates, job)) in [
            ("2020 - 2022", "Hotel Jacaranda, front desk"),
            ("2018 - 2020", "Hotel Mirador, night clerk"),
            ("2016 - 2018", "Cafe Lumbre, waiter"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 100.0 + 30.0 * index as f32;
            write(&mut page, 40.0, y, dates);
            write(&mut page, 150.0, y, job);
        }
        assert_eq!(
            texts(&arrange(&[page]))[0],
            "2020 - 2022\tHotel Jacaranda, front desk"
        );
    }

    #[test]
    fn a_broken_paragraph_is_joined_without_its_hyphen() {
        let mut page = page();
        write(
            &mut page,
            40.0,
            100.0,
            "Checked in guests in a hotel of 84 rooms, with sixty arri-",
        );
        write(&mut page, 40.0, 112.0, "vals in one day of the fair.");
        write(&mut page, 40.0, 124.0, "Closed the desk.");
        assert_eq!(
            texts(&arrange(&[page])),
            [
                "Checked in guests in a hotel of 84 rooms, with sixty arrivals in one day of the fair.",
                "Closed the desk.",
            ]
        );
    }

    #[test]
    fn the_row_below_a_period_at_the_edge_is_not_the_rest_of_it() {
        let mut page = page();
        write(&mut page, 40.0, 100.0, "Night shift nurse");
        write(&mut page, 320.0, 100.0, "ene 2025 - actualidad");
        write(&mut page, 40.0, 112.0, "Hospital Jacaranda, Puebla");
        assert_eq!(
            texts(&arrange(&[page])),
            [
                "Night shift nurse\tene 2025 - actualidad",
                "Hospital Jacaranda, Puebla"
            ]
        );
    }

    #[test]
    fn the_items_of_a_narrow_list_stay_apart() {
        let mut page = page();
        write(&mut page, 40.0, 100.0, "Native Spanish");
        write(&mut page, 40.0, 112.0, "Upper English");
        write(&mut page, 40.0, 124.0, "Closing of the");
        write(&mut page, 40.0, 136.0, "Mirador desk");
        assert_eq!(
            texts(&arrange(&[page])),
            [
                "Native Spanish",
                "Upper English",
                "Closing of the Mirador desk"
            ]
        );
    }

    #[test]
    fn a_list_without_signs_has_one_line_for_each_item() {
        let mut page = page();
        let rows = [
            "Closed the front desk every night and counted the cash of the whole day",
            "Trained two new clerks in the booking system of the hotel in one month",
            "Answered the calls of the guests, and wrote down what each one of them",
            "had asked for in the morning",
            "Ordered the linen of eighty rooms with three suppliers from the region",
            "Kept the keys",
        ];
        for (index, row) in rows.into_iter().enumerate() {
            write(&mut page, 40.0, 100.0 + 12.0 * index as f32, row);
        }
        assert_eq!(texts(&arrange(&[page])).len(), 5);
    }

    #[test]
    fn a_row_that_closes_a_parenthesis_goes_on() {
        let mut page = page();
        write(
            &mut page,
            40.0,
            100.0,
            "Course of front desk at Hotel Mirador (2023/02",
        );
        write(&mut page, 40.0, 112.0, "– 2023/07)");
        assert_eq!(
            texts(&arrange(&[page])),
            ["Course of front desk at Hotel Mirador (2023/02 – 2023/07)"]
        );
    }

    #[test]
    fn a_period_at_the_top_of_a_page_is_content() {
        let mut first = page();
        write(&mut first, 40.0, 100.0, "Hotel Jacaranda");
        let mut second = page();
        write(&mut second, 40.0, 40.0, "2013 – 2017");
        write(&mut second, 40.0, 100.0, "Hotel Mirador");
        assert!(
            arrange(&[first, second])
                .lines
                .iter()
                .all(|line| !line.furniture)
        );
    }

    #[test]
    fn the_name_with_a_page_number_is_not_content() {
        let mut first = page();
        write(&mut first, 40.0, 100.0, "Rosa Tamez");
        let mut second = page();
        write(&mut second, 40.0, 90.0, "Rosa Tamez");
        write(&mut second, 400.0, 90.0, "2");
        write(&mut second, 40.0, 130.0, "Hotel Mirador");
        let furniture: Vec<bool> = arrange(&[first, second])
            .lines
            .iter()
            .map(|line| line.furniture)
            .collect();
        assert_eq!(furniture, [false, true, false]);
    }

    #[test]
    fn the_number_of_a_page_is_not_content() {
        let mut first = page();
        write(&mut first, 40.0, 100.0, "Hotel Jacaranda");
        write(&mut first, 300.0, 780.0, "Page 1");
        let mut second = page();
        write(&mut second, 40.0, 100.0, "Hotel Mirador");
        write(&mut second, 300.0, 780.0, "Page 2");
        let sheet = arrange(&[first, second]);
        let furniture: Vec<String> = sheet
            .lines
            .iter()
            .filter(|line| line.furniture)
            .map(Line::text)
            .collect();
        assert_eq!(furniture, ["Page 1", "Page 2"]);
    }

    #[test]
    fn the_header_of_every_page_is_content_once() {
        let with = |line: &str| {
            let mut one = page();
            write(&mut one, 40.0, 40.0, "Rosa Tamez");
            write(&mut one, 40.0, 55.0, "rosa@example.com | 81 5555 0101");
            write(&mut one, 40.0, 120.0, line);
            write(&mut one, 40.0, 780.0, "Driving license, type B");
            one
        };
        let sheet = arrange(&[with("Closed the cash desk"), with("Trained two clerks")]);
        let content: Vec<String> = sheet
            .lines
            .iter()
            .filter(|line| !line.furniture)
            .map(Line::text)
            .collect();
        assert_eq!(
            content,
            [
                "Rosa Tamez",
                "rosa@example.com | 81 5555 0101",
                "Closed the cash desk",
                "Trained two clerks",
            ]
        );
        let found = crate::incoming::incoming(&sheet);
        let count = |text: &str| {
            let passages = found.unplaced.iter();
            passages.filter(|passage| passage.text == text).count()
        };
        assert_eq!(count("Driving license, type B"), 1);
        assert_eq!(count("rosa@example.com | 81 5555 0101"), 0);
    }

    #[test]
    fn letters_without_written_spaces_get_them_from_the_gaps() {
        let mut page = page();
        write(&mut page, 40.0, 100.0, "Hotel");
        write(&mut page, 68.0, 100.0, "Mirador");
        assert_eq!(texts(&arrange(&[page])), ["Hotel Mirador"]);
    }
}
