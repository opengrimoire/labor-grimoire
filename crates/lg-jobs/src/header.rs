//! What the first lines of a posting say: its title, company, place, pay, contract and date. The phrases are data, in
//! `header.toml`.
//!
//! Each field is a piece of the posting with its own words. What is not clear stays empty, because a wrong company is
//! worse than an empty one. Nothing here knows the person.

use std::ops::Range;
use std::sync::LazyLock;

use jiff::ToSpan;
use jiff::civil::Date;
use lg_core::language::Language;
use lg_core::text::{Phrase, PhraseError, Word};
use serde::{Deserialize, Serialize};

use crate::requirement::{BodyLine, body, sentences, words_at};

/// A line with more words is prose, unless it has several pieces.
const LONGEST_LINE: usize = 14;
/// A line with several pieces can have this many words.
const LONGEST_LINE_OF_PIECES: usize = 30;
/// The most lines at the start that can name the job. Lines that the page added do not count.
const MOST_LINES: usize = 12;
/// The most words of a title, a company or a place.
const LONGEST_NAME: usize = 14;
/// Words such as "de" and "del" can be in the middle of a name.
const SHORT_WORD: usize = 3;
/// The most lines of prose that are read for the name of the job.
const LINES_OF_PROSE: usize = 8;
/// A word that names a job comes at most this many words after "we are looking for".
const LAST_PLACE_OF_A_ROLE: usize = 3;
/// The most words of a title in prose.
const LONGEST_TITLE_IN_PROSE: usize = 7;
/// The most words of the name of a company in prose.
const LONGEST_COMPANY_IN_PROSE: usize = 6;
/// Words that say what an amount is for are at most this many words before it.
const WORDS_BEFORE_AN_AMOUNT: usize = 4;
/// Older dates than this many days are not of a posting.
const MOST_DAYS: i64 = 365;

/// What a posting says about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// The name of the job.
    pub title: Option<String>,
    /// Who offers it.
    pub company: Option<String>,
    /// Where it is, also "Remote".
    pub place: Option<String>,
    /// The pay, with the words of the posting.
    pub salary: Option<String>,
    /// The kind of contract, with the words of the posting.
    pub contract: Option<String>,
    /// The day when it was published.
    pub posted: Option<Date>,
    /// The language of the text, not of the title.
    pub language: Language,
}

/// Reads what a posting says about itself. `today` gives a day to words such as "3 days ago".
#[must_use]
pub fn header(posting: &str, today: Date) -> Header {
    let lines = body(posting);
    let head = Head::read(posting, &lines);
    let labels = |phrases: &Phrases| label(posting, &lines, phrases);
    let text = |place: Range<usize>| posting[place].to_owned();
    let title = labels(&RULES.label.title)
        .or_else(|| head.title.map(|index| head.pieces[index].place.clone()))
        .or_else(|| title_in_prose(posting, &lines));
    let company = labels(&RULES.label.company)
        .or_else(|| company_in_heading(posting, &lines))
        .or_else(|| head.company())
        .or_else(|| company_in_prose(posting, &lines));
    // A label can have the address of the interview, so a known place at the start wins over it.
    let is_known = |place: &Range<usize>| {
        let words = words_at(posting, place.clone());
        RULES.place.name.is_in(&words) || RULES.place.remote.is_in(&words)
    };
    let labeled = labels(&RULES.label.place);
    let place = labeled
        .clone()
        .filter(is_known)
        .or_else(|| head.place())
        .or(labeled);
    // "Job type: full-time" says nothing about the contract.
    let is_contract = |place: &Range<usize>| !RULES.mode.is_in(&words_at(posting, place.clone()));
    Header {
        title: title.map(text),
        company: company.map(text),
        place: place.map(text),
        salary: salary(posting, &lines).map(text),
        contract: labels(&RULES.label.contract).filter(is_contract).map(text),
        posted: posted(&lines, today),
        language: language(posting, &lines),
    }
}

/// The title is often in English in a posting in Spanish, so only the lines of prose say the language. A posting without
/// prose has only its lines.
fn language(posting: &str, lines: &[BodyLine]) -> Language {
    let texts = |is_counted: fn(&BodyLine) -> bool| -> Vec<String> {
        lines
            .iter()
            .filter(|line| is_counted(line))
            .map(|line| posting[line.place.clone()].to_owned())
            .collect()
    };
    let prose = texts(|line| line.words.len() > LONGEST_LINE);
    Language::of(if prose.is_empty() {
        texts(|_| true)
    } else {
        prose
    })
}

/// What a piece of a line at the start is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The page or the group added it, or it only calls for attention.
    Skip,
    Role,
    Company,
    Place,
    Unknown,
}

#[derive(Debug)]
struct Piece {
    place: Range<usize>,
    kind: Kind,
}

/// The short lines before the text, in pieces.
struct Head {
    pieces: Vec<Piece>,
    /// The piece that names the job.
    title: Option<usize>,
}

impl Head {
    fn read(posting: &str, lines: &[BodyLine]) -> Self {
        let mut pieces: Vec<Piece> = Vec::new();
        let mut count = 0;
        for line in lines {
            let parts = parts(posting, line.place.clone());
            let longest = if parts.len() > 1 {
                LONGEST_LINE_OF_PIECES
            } else {
                LONGEST_LINE
            };
            if is_menu(posting, line) {
                continue;
            }
            let has_title = pieces.iter().any(|piece: &Piece| piece.kind == Kind::Role);
            // A menu has the same words as a heading, such as "Who we are".
            if line.heading.is_some() && !has_title {
                count += 1;
                continue;
            }
            if line.words.len() > longest || line.heading.is_some() || count >= MOST_LINES {
                break;
            }
            let new: Vec<Piece> = parts
                .into_iter()
                .flat_map(|place| Piece::read(posting, place))
                .collect();
            count += usize::from(new.iter().any(|piece| piece.kind != Kind::Skip));
            pieces.extend(new);
        }
        let title = pieces.iter().position(|piece| piece.kind == Kind::Role);
        Self { pieces, title }
    }

    /// The first piece with a word of a company. The piece after the title is no evidence: it was wrong as often as right.
    fn company(&self) -> Option<Range<usize>> {
        self.pieces
            .iter()
            .find(|piece| piece.kind == Kind::Company)
            .map(|piece| piece.place.clone())
    }

    fn place(&self) -> Option<Range<usize>> {
        self.pieces
            .get(self.title.map_or(0, |title| title + 1)..)?
            .iter()
            .find(|piece| piece.kind == Kind::Place)
            .map(|piece| piece.place.clone())
    }
}

impl Piece {
    /// Most pieces are one thing. "We're hiring a cook at Casa Nube" and "Casa Nube, Puebla" are two.
    fn read(posting: &str, place: Range<usize>) -> Vec<Self> {
        let place = without_mode(posting, place);
        let words = words_at(posting, place.clone());
        if words.is_empty() {
            return Vec::new();
        }
        let kind = if words.len() > LONGEST_NAME {
            Kind::Skip
        } else {
            RULES.kind(posting, &words)
        };
        if kind == Kind::Role
            && let Some(title) = title_in_sentence(posting, &words)
        {
            let employer = employer(posting, &words[title.end..]);
            let title = Self {
                place: place_of(&words[title]),
                kind,
            };
            return std::iter::once(title).chain(employer).collect();
        }
        if matches!(kind, Kind::Role | Kind::Company)
            && let Some(tail) = place_at_the_end(posting, &words)
        {
            let name = trimmed(posting, place.start..words[tail].place.start);
            return vec![
                Self { place: name, kind },
                Self {
                    place: words[tail].place.start..place.end,
                    kind: Kind::Place,
                },
            ];
        }
        vec![Self { place, kind }]
    }
}

fn place_of(words: &[Word]) -> Range<usize> {
    words[0].place.start..words[words.len() - 1].place.end
}

/// The first word of a place after a comma, as in "Casa Nube, Puebla" and "Cook, Austin, TX".
fn place_at_the_end(posting: &str, words: &[Word]) -> Option<usize> {
    (1..words.len()).find(|index| {
        let is_code = index + 1 == words.len() && RULES.place.code.is_at(words, *index);
        has_name(posting, &words[*index].place)
            && posting[words[index - 1].place.end..words[*index].place.start].contains(',')
            && (is_code || RULES.place.name.is_at(words, *index))
    })
}

/// The company or the place after the name of the job, as in "a cook at Casa Nube".
fn employer(posting: &str, words: &[Word]) -> Option<Piece> {
    let start = RULES.company.employer.end_at_start(words)?;
    let rest = &words[start..];
    let name = &rest[..end_of_name(posting, rest)];
    if name.is_empty() {
        return None;
    }
    let kind = match RULES.kind(posting, name) {
        Kind::Unknown => Kind::Company,
        kind => kind,
    };
    Some(Piece {
        place: place_of(name),
        kind,
    })
}

/// Whether a line is a menu, a row of buttons or the way to the page.
fn is_menu(posting: &str, line: &BodyLine) -> bool {
    let text = &posting[line.place.clone()];
    text.matches(" > ").count() > 1
        || text.matches(" » ").count() > 1
        || (text.contains('[') && text.contains(']'))
        || RULES.menu.is_in(&line.words)
}

/// Whether the text begins with a capital letter, as a name does.
fn has_name(posting: &str, place: &Range<usize>) -> bool {
    posting[place.clone()]
        .chars()
        .next()
        .is_some_and(char::is_uppercase)
}

/// Splits a line at the signs that people put between a title, a company and a place.
fn parts(posting: &str, place: Range<usize>) -> Vec<Range<usize>> {
    let text = &posting[place.clone()];
    let mut found = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while let Some(letter) = text[index..].chars().next() {
        let rest = &text[index..];
        let length = [" - ", " – ", " — ", "  "]
            .iter()
            .find(|sign| rest.starts_with(**sign))
            .map(|sign| sign.len())
            .or_else(|| is_divider(letter).then(|| letter.len_utf8()));
        if let Some(length) = length {
            found.push(start..index);
            index += length;
            start = index;
        } else {
            index += letter.len_utf8();
        }
    }
    found.push(start..text.len());
    found
        .into_iter()
        .map(|part| trimmed(posting, place.start + part.start..place.start + part.end))
        .filter(|part| !part.is_empty())
        .collect()
}

/// Whether a sign alone divides two pieces, such as a bar, a dot in the middle, a star or an emoji.
fn is_divider(letter: char) -> bool {
    matches!(letter, '|' | '·' | '•' | '\t')
        || matches!(u32::from(letter), 0x2190..=0x2bff | 0x1f000..=0x1faff)
}

/// Removes the signs at both ends. A last dot stays, because it can belong to "S.A.".
fn trimmed(posting: &str, place: Range<usize>) -> Range<usize> {
    let text = &posting[place.clone()];
    let start = text
        .find(|letter: char| letter.is_alphanumeric() || letter == '$')
        .unwrap_or(text.len());
    let text = &text[start..];
    let end = text
        .trim_end_matches(|letter: char| {
            !letter.is_alphanumeric() && !matches!(letter, ')' | '.' | '+' | '#')
        })
        .len();
    place.start + start..place.start + start + end
}

/// Removes the parts at the end that say when or how the work is, as in "Austin, TX (hybrid)".
fn without_mode(posting: &str, place: Range<usize>) -> Range<usize> {
    let mut place = place;
    loop {
        let text = &posting[place.clone()];
        let cut = if text.ends_with(')') {
            text.rfind('(')
        } else {
            text.rfind(',')
        };
        let Some(cut) = cut.filter(|cut| *cut > 0) else {
            return place;
        };
        let rest = words_at(posting, place.start + cut..place.end);
        if !RULES.mode.is_in(&rest) {
            return place;
        }
        place = trimmed(posting, place.start..place.start + cut);
    }
}

/// What follows a label such as "Company:", in its line or in the next one.
fn label(posting: &str, lines: &[BodyLine], phrases: &Phrases) -> Option<Range<usize>> {
    lines.iter().enumerate().find_map(|(index, line)| {
        let text = &posting[line.place.clone()];
        let colon = text.find(':')?;
        let name = words_at(posting, line.place.start..line.place.start + colon);
        if !phrases.is_in(&name) {
            return None;
        }
        let same_line = trimmed(posting, line.place.start + colon + 1..line.place.end);
        let value = if same_line.is_empty() {
            let next = lines.get(index + 1).filter(|next| next.heading.is_none())?;
            trimmed(posting, next.place.clone())
        } else {
            same_line
        };
        let value = without_mode(posting, value);
        let count = words_at(posting, value.clone()).len();
        (1..=LONGEST_NAME).contains(&count).then_some(value)
    })
}

fn title_in_prose(posting: &str, lines: &[BodyLine]) -> Option<Range<usize>> {
    lines
        .iter()
        .take(LINES_OF_PROSE)
        .flat_map(|line| sentences(&line.words))
        .find_map(|sentence| Some(place_of(&sentence[title_in_sentence(posting, sentence)?])))
}

/// The words after "we are looking for", when one of the first names a job.
fn title_in_sentence(posting: &str, sentence: &[Word]) -> Option<Range<usize>> {
    let start = RULES.title.lead.last_end(sentence)?;
    let rest = &sentence[start..];
    let role = RULES.title.role.first(rest)?;
    if role.start >= LAST_PLACE_OF_A_ROLE {
        return None;
    }
    let end = (role.end..rest.len())
        .find(|index| {
            RULES.title.end.is_at(rest, *index)
                || posting[rest[index - 1].place.end..rest[*index].place.start]
                    .contains([',', '(', '|', ';'])
        })
        .unwrap_or(rest.len());
    (end <= LONGEST_TITLE_IN_PROSE).then_some(start..start + end)
}

/// The name in a heading such as "About Lodgewren".
fn company_in_heading(posting: &str, lines: &[BodyLine]) -> Option<Range<usize>> {
    lines.iter().find_map(|line| {
        let start = RULES.company.heading.end_at_start(&line.words)?;
        let name = &line.words[start..];
        let is_name = end_of_name(posting, name) == name.len() && is_company(name);
        is_name.then(|| place_of(name))
    })
}

/// Whether words with capital letters can be the name of a company.
fn is_company(name: &[Word]) -> bool {
    (1..=LONGEST_COMPANY_IN_PROSE).contains(&name.len())
        && !RULES.company.never.is_at(name, 0)
        && !RULES.place.name.is_all(name)
        && !RULES.title.role.is_in(name)
}

/// A name with capital letters where a company presents itself, as in "We're Lodgewren, a small company".
fn company_in_prose(posting: &str, lines: &[BodyLine]) -> Option<Range<usize>> {
    lines
        .iter()
        .flat_map(|line| sentences(&line.words))
        .find_map(|sentence| {
            quoted_before_asking(posting, sentence).or_else(|| {
                let is_capitals = |word: &Word| {
                    let text = &posting[word.place.clone()];
                    !text.chars().any(char::is_lowercase)
                };
                if sentence.iter().all(is_capitals) {
                    return None;
                }
                let start = RULES.company.lead.end_at_start(sentence).unwrap_or(0);
                let rest = &sentence[start..];
                let (name, after) = rest.split_at(end_of_name(posting, rest));
                let is_named = if start == 0 {
                    RULES.company.asks.is_at(after, 0) || RULES.company.presents.is_at(after, 0)
                } else {
                    RULES.company.after.is_at(after, 0)
                        || (after.is_empty() && RULES.company.alone.is_at(sentence, 0))
                        || RULES.company.word.is_in(name)
                };
                (is_named && is_company(name)).then(|| place_of(name))
            })
        })
}

/// The text in quotes before "is hiring", which is the only sign of a name in a text with only capital letters.
fn quoted_before_asking(posting: &str, sentence: &[Word]) -> Option<Range<usize>> {
    let asks = (1..sentence.len()).find(|index| RULES.company.asks.is_at(sentence, *index))?;
    let before = sentence[0].place.start..sentence[asks].place.start;
    let text = &posting[before.clone()];
    let close = text.rfind(['"', '”', '»'])?;
    let open = text[..close].rfind(['"', '“', '«'])?;
    let name = trimmed(posting, before.start + open..before.start + close);
    (!name.is_empty()).then_some(name)
}

/// How many words at the start are a name: words with a capital letter, and the short ones between them.
fn end_of_name(posting: &str, words: &[Word]) -> usize {
    let mut end = 0;
    for (index, word) in words.iter().enumerate() {
        let has_sign = index > 0
            && posting[words[index - 1].place.end..word.place.start].contains([',', '(', ':']);
        if has_sign {
            break;
        }
        if has_name(posting, &word.place) {
            end = index + 1;
        } else if index == 0 || !matches!(word.plain.as_str(), "de" | "del" | "la" | "y" | "of") {
            break;
        }
    }
    end
}

/// The first amount that a word such as "salary" or "we pay" introduces, or that stands alone with its currency in a
/// short line.
fn salary(posting: &str, lines: &[BodyLine]) -> Option<Range<usize>> {
    lines.iter().find_map(|line| {
        let is_short = line.words.len() <= LONGEST_LINE;
        sentences_with_colon(posting, &line.words)
            .find_map(|sentence| amount(posting, sentence, is_short))
    })
}

/// "Salary: $900" is one thought, but the colon ends a sentence for a phrase.
fn sentences_with_colon<'a>(
    posting: &'a str,
    words: &'a [Word],
) -> impl Iterator<Item = &'a [Word]> {
    words.chunk_by(|before, next| {
        !next.starts_sentence || posting[before.place.end..next.place.start].starts_with(':')
    })
}

fn amount(posting: &str, sentence: &[Word], is_short: bool) -> Option<Range<usize>> {
    let rules = &RULES.salary;
    let is_number = |word: &Word| word.plain.starts_with(|first: char| first.is_ascii_digit());
    let mut index = sentence.iter().position(is_number)?;
    // The colon of a label ends a sentence for a phrase, so the cue is looked for in the words alone. It is looked for
    // once, because a hostile text can have a number in each word.
    let cue_end = (0..sentence.len())
        .filter_map(|place| rules.cue.end_from(sentence, place))
        .min();
    while index < sentence.len() {
        if !is_number(&sentence[index]) {
            index += 1;
            continue;
        }
        let mut end = index + 1;
        while end < sentence.len() && !is_divided(posting, &sentence[end - 1], &sentence[end]) {
            let Some(next) = rules.goes_on.end_from(sentence, end) else {
                break;
            };
            end = next;
        }
        while end > index + 1 && !rules.last.is_at(&sentence[..end], end - 1) {
            end -= 1;
        }
        // "MXN 38,000"
        let has_currency_before = index > 0 && rules.currency.is_at(&sentence[..index], index - 1);
        let from = index - usize::from(has_currency_before);
        let found = &sentence[from..end];
        let before = &posting[..found[0].place.start];
        let start = before.trim_end_matches(['$', '€', '£']).len();
        let has_currency = start < before.len() || rules.currency.is_in(found);
        let near = &sentence[from.saturating_sub(WORDS_BEFORE_AN_AMOUNT)..from];
        let has_cue = cue_end.is_some_and(|end| end <= from);
        let is_other = rules.other.is_in(near)
            || sentence.get(end).is_some_and(|word| {
                !posting[sentence[end - 1].place.end..word.place.start].contains(['+', ',', '('])
                    && rules.other.is_at(sentence, end)
            });
        // "$28/hour"
        let has_period = rules.period.is_in(found) || posting[place_of(found)].contains('/');
        let is_large = sentence[index].plain.contains([',', '.'])
            || sentence[index].plain.len() > 2
            || has_period
            || rules.thousand.is_in(found);
        let is_pay = has_cue && (has_currency || has_period || rules.gross.is_in(found));
        let is_alone = has_currency && (has_period || (is_short && from == 0));
        if !is_other && is_large && (is_pay || is_alone) {
            return Some(start..found[found.len() - 1].place.end);
        }
        index = end;
    }
    None
}

/// Whether a sign between two words ends an amount.
fn is_divided(posting: &str, one: &Word, other: &Word) -> bool {
    posting[one.place.end..other.place.start].contains([',', '+', ';', '.', '|', '·'])
}

/// A day that the text says exactly. "2 weeks ago" is not one.
fn posted(lines: &[BodyLine], today: Date) -> Option<Date> {
    let rules = &RULES.posted;
    lines
        .iter()
        .filter(|line| line.words.len() <= LONGEST_LINE_OF_PIECES)
        .flat_map(|line| sentences(&line.words))
        .find_map(|sentence| {
            if rules.today.is_in(sentence) {
                return Some(today);
            }
            let days = if rules.yesterday.is_in(sentence) {
                1
            } else {
                let found = rules.days.first(sentence)?;
                sentence[found]
                    .iter()
                    .find_map(|word| word.plain.parse::<i64>().ok())
                    .filter(|days| (0..=MOST_DAYS).contains(days))?
            };
            today.checked_sub(days.days()).ok()
        })
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    Rules::read_data(include_str!("header.toml")).expect("a test reads the same rules")
});

/// Phrases that mean the same, without the ones that use the same words for something else.
#[derive(Deserialize)]
#[serde(try_from = "PhrasesFile")]
struct Phrases {
    any: Vec<Phrase>,
    unless: Vec<Phrase>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PhrasesFile {
    Any(Vec<String>),
    Unless {
        any: Vec<String>,
        unless: Vec<String>,
    },
}

impl TryFrom<PhrasesFile> for Phrases {
    type Error = PhraseError;

    fn try_from(file: PhrasesFile) -> Result<Self, Self::Error> {
        let (any, unless) = match file {
            PhrasesFile::Any(any) => (any, Vec::new()),
            PhrasesFile::Unless { any, unless } => (any, unless),
        };
        let parse = |texts: Vec<String>| {
            texts
                .iter()
                .map(|text| Phrase::parse(text))
                .collect::<Result<Vec<_>, _>>()
        };
        Ok(Self {
            any: parse(any)?,
            unless: parse(unless)?,
        })
    }
}

impl Phrases {
    fn is_excepted(&self, words: &[Word]) -> bool {
        self.unless
            .iter()
            .any(|phrase| phrase.find(words).is_some())
    }

    /// The first match, and the longest of those that begin at its word.
    fn first(&self, words: &[Word]) -> Option<Range<usize>> {
        self.any
            .iter()
            .filter_map(|phrase| phrase.find(words))
            .min_by_key(|place| (place.start, usize::MAX - place.end))
            .filter(|_| !self.is_excepted(words))
    }

    fn is_in(&self, words: &[Word]) -> bool {
        self.first(words).is_some()
    }

    fn is_at(&self, words: &[Word], index: usize) -> bool {
        self.end_from(words, index).is_some()
    }

    /// The end of the longest match that begins at a word.
    fn end_from(&self, words: &[Word], index: usize) -> Option<usize> {
        self.any
            .iter()
            .filter_map(|phrase| phrase.at(words, index))
            .map(|place| place.end)
            .max()
    }

    fn end_at_start(&self, words: &[Word]) -> Option<usize> {
        self.end_from(words, 0)
    }

    /// The end of the last match that has a word after it.
    fn last_end(&self, words: &[Word]) -> Option<usize> {
        (0..words.len())
            .filter_map(|index| self.end_from(words, index))
            .filter(|end| *end < words.len())
            .max()
    }

    /// Whether one match covers every word.
    fn is_all(&self, words: &[Word]) -> bool {
        self.end_from(words, 0) == Some(words.len())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    /// Lines that the page added, wherever they are.
    menu: Phrases,
    /// Pieces that are not about the job.
    skip: Phrases,
    /// Words that call for attention. A piece that also names the job is still its title.
    loud: Phrases,
    /// When or how the work is.
    mode: Phrases,
    label: LabelRules,
    title: TitleRules,
    company: CompanyRules,
    place: PlaceRules,
    salary: SalaryRules,
    posted: PostedRules,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LabelRules {
    title: Phrases,
    company: Phrases,
    place: Phrases,
    contract: Phrases,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleRules {
    role: Phrases,
    lead: Phrases,
    end: Phrases,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompanyRules {
    legal: Phrases,
    word: Phrases,
    lead: Phrases,
    after: Phrases,
    asks: Phrases,
    employer: Phrases,
    heading: Phrases,
    presents: Phrases,
    never: Phrases,
    alone: Phrases,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceRules {
    remote: Phrases,
    name: Phrases,
    code: Phrases,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SalaryRules {
    cue: Phrases,
    other: Phrases,
    goes_on: Phrases,
    last: Phrases,
    currency: Phrases,
    period: Phrases,
    gross: Phrases,
    thousand: Phrases,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PostedRules {
    today: Phrases,
    yesterday: Phrases,
    days: Phrases,
}

impl Rules {
    fn read_data(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    fn kind(&self, posting: &str, words: &[Word]) -> Kind {
        if self.skip.is_in(words) || posting[..words[0].place.start].ends_with(['$', '€', '£']) {
            return Kind::Skip;
        }
        let role = self.title.role.first(words);
        let name = end_of_name(posting, words);
        let is_company = self.company.word.is_in(&words[..name]);
        if self.company.legal.is_in(words) {
            return Kind::Company;
        }
        if let Some(role) = role {
            // In English the job is the last word, and in Spanish the first: "Hotel Receptionist", "Cajero de banco".
            let is_name_of_job = !is_company || role.start == 0 || role.end == words.len();
            return if is_name_of_job {
                Kind::Role
            } else {
                Kind::Company
            };
        }
        if is_company {
            Kind::Company
        } else if self.place.remote.is_in(words) || self.is_place(posting, words) {
            Kind::Place
        } else if self.loud.is_in(words)
            || self.mode.is_in(words)
            || self.place.name.is_in(words)
            || posting[place_of(words)].contains(':')
        {
            Kind::Skip
        } else {
            Kind::Unknown
        }
    }

    /// Whether the words are only a place, such as "Centro, Puebla", and not a sentence that has one.
    fn is_place(&self, posting: &str, words: &[Word]) -> bool {
        // "Austin, TX 78701"
        let last = words
            .iter()
            .rposition(|word| !word.plain.starts_with(|first: char| first.is_ascii_digit()))
            .unwrap_or(0);
        let has_code = last > 0
            && posting[words[last - 1].place.end..words[last].place.start].contains(',')
            && self.place.code.is_at(words, last);
        let known = self.place.name.first(words);
        let before = known.map_or(last, |known| known.start);
        (has_code || self.place.name.is_in(words))
            && words[..before]
                .iter()
                .all(|word| has_name(posting, &word.place) || word.plain.len() <= SHORT_WORD)
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn read(posting: &str) -> Header {
        header(posting, date(2026, 3, 10))
    }

    #[test]
    fn the_rules_can_be_read() {
        if let Err(error) = Rules::read_data(include_str!("header.toml")) {
            panic!("{error}");
        }
    }

    #[test]
    fn the_first_lines_give_each_field() {
        let found = read(
            "Inicio > Empleos > Almacén > Puebla\n\nJefe de Almacén\nGrupo Robledal\nCholula, Puebla\n\
             Publicado hace 3 días · 12 personas ya se postularon\n$14,000 a $16,000 mensuales brutos\n\n\
             Sobre nosotros\nSomos una empresa que guarda y reparte los muebles de otras empresas en el centro del país.",
        );
        assert_eq!(found.title.as_deref(), Some("Jefe de Almacén"));
        assert_eq!(found.company.as_deref(), Some("Grupo Robledal"));
        assert_eq!(found.place.as_deref(), Some("Cholula, Puebla"));
        assert_eq!(
            found.salary.as_deref(),
            Some("$14,000 a $16,000 mensuales brutos")
        );
        assert_eq!(found.posted, Some(date(2026, 3, 7)));
        assert_eq!(found.language, Language::Es);
    }

    #[test]
    fn a_title_in_english_does_not_change_the_language() {
        let found = read(
            "Warehouse Lead for the Night Shift\n\nBuscamos a una persona con ganas de aprender que dirija el turno de la \
             noche en el almacén de la ciudad y que revise los pedidos.",
        );
        assert_eq!(found.language, Language::Es);
    }

    #[test]
    fn a_voucher_or_a_bonus_is_not_the_salary() {
        let found = read(
            "Cajera\nOfrecemos\n- Vales de despensa de $1,100 mensuales\n- Bono de puntualidad de $600 mensuales",
        );
        assert_eq!(found.salary, None);
    }

    #[test]
    fn the_salary_of_another_job_is_not_the_one_of_this_job() {
        let text = "Atiende a los clientes, cobra, cuenta el dinero y deja limpia la caja al final del turno. ";
        let found = read(&format!(
            "Cajera\nTienda Roble\n\n{}\n\nEmpleos similares\nCajero\n$9,000 al mes",
            text.repeat(4)
        ));
        assert_eq!(found.salary, None);
    }

    #[test]
    fn a_message_gives_the_job_that_it_asks_for() {
        let found = read(
            "Hola! Se solicita ayudante de cocina para turno de noche, pagamos 1,800 por semana",
        );
        assert_eq!(found.title.as_deref(), Some("ayudante de cocina"));
        assert_eq!(found.salary.as_deref(), Some("1,800 por semana"));
        assert_eq!(found.company, None);
        assert_eq!(found.place, None);
    }

    #[test]
    fn a_menu_before_the_title_is_not_the_end_of_the_first_lines() {
        let found = read(
            "Skip to content\nAbout us   Careers   Contact\nLine Cook\nCasa Roble Group\nAustin, TX 78701\n\n\
             You will prepare the food of the evening with a team of four people.",
        );
        assert_eq!(found.title.as_deref(), Some("Line Cook"));
        assert_eq!(found.place.as_deref(), Some("Austin, TX 78701"));
    }

    #[test]
    fn a_place_in_a_sentence_can_be_another_one() {
        let found = read(
            "Physiotherapist\n\nWe need somebody to join the team of the clinic in Barnstaple, Devon. \
             Our offices are in Chicago, Illinois.",
        );
        assert_eq!(found.place, None);
    }

    #[test]
    fn the_address_of_the_interview_does_not_replace_the_city() {
        let found = read(
            "Recepcionista\nGuadalajara, Jalisco\n\nAtiende a las personas que llegan a la clínica y contesta el teléfono.\n\
             Ubicación: Calle Inventada 12, segundo piso",
        );
        assert_eq!(found.place.as_deref(), Some("Guadalajara, Jalisco"));
    }

    #[test]
    fn money_for_learning_is_not_the_salary() {
        let found = read("Lab Technician\nBenefits\n- £500 a year towards learning");
        assert_eq!(found.salary, None);
    }

    #[test]
    fn weeks_do_not_give_a_day() {
        assert_eq!(read("Cook\nPosted 2 weeks ago").posted, None);
        assert_eq!(
            read("Cook\nPosted yesterday").posted,
            Some(date(2026, 3, 9))
        );
    }

    #[test]
    fn a_text_that_names_nothing_gives_nothing() {
        for posting in ["", "\n\n", "🚨🚨", "?", "Hola, ¿sigue disponible?"] {
            let found = read(posting);
            assert_eq!(
                [
                    found.title,
                    found.company,
                    found.place,
                    found.salary,
                    found.contract
                ],
                [const { None }; 5]
            );
        }
    }
}
