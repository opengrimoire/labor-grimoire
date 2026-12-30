//! Words of a text and phrases that match them. Requirements of a posting, kinds of questions and headings of a CV
//! all look for phrases, and this is the one place that says when two words are the same.

use std::fmt;
use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The most words that a gap (`~`) can skip.
const LONGEST_GAP: usize = 6;
/// The most times that a group with a star repeats.
const MOST_REPEATS: usize = 6;

/// Returns the text in lower case without accents. The letter ñ also loses its mark, because many people type without
/// it.
#[must_use]
pub fn plain(text: &str) -> String {
    text.nfkd()
        .filter(|letter| !is_combining_mark(*letter))
        .flat_map(char::to_lowercase)
        .collect()
}

/// A text without its case, accents, extra spaces and last sign. Two texts with the same one say the same.
#[must_use]
pub fn comparable(text: &str) -> String {
    let words: Vec<String> = text.split_whitespace().map(plain).collect();
    words
        .join(" ")
        .trim_end_matches(['.', ',', ';', ':'])
        .to_owned()
}

/// Whether two texts say the same, by [`comparable`].
#[must_use]
pub fn is_same(one: &str, other: &str) -> bool {
    comparable(one) == comparable(other)
}

/// Whether a text has all the words of a search. A word of the search can be only the start of one. Both come from
/// [`comparable`].
#[must_use]
pub fn has_words(text: &str, search: &str) -> bool {
    let starts = |word: &str| {
        text.match_indices(word).any(|(place, _)| {
            !text[..place]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
        })
    };
    search
        .split(' ')
        .filter(|word| !word.is_empty())
        .all(starts)
}

/// The address of a page without the parts that people leave out. Two addresses with the same one are the same page.
#[must_use]
pub fn comparable_address(url: &str) -> String {
    let url = url.trim().to_lowercase();
    let url = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
    let url = url.strip_prefix("www.").unwrap_or(url);
    url.trim_end_matches('/').to_owned()
}

/// Whether a sign has no width and is not part of a word. Some of them change the order of the letters on the screen,
/// and others carry a text that nobody sees.
#[must_use]
pub const fn is_invisible(sign: char) -> bool {
    matches!(
        sign,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{17b4}'
            | '\u{17b5}'
            | '\u{180e}'
            | '\u{3164}'
            | '\u{ffa0}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// Writes a pasted text in the regular form in which it is saved: one kind of line end and of space, letters with their
/// accents in one sign, at most one empty line, and nothing that is there but cannot be seen.
#[must_use]
pub fn regular(text: &str) -> String {
    let ends = text.replace("\r\n", "\n");
    let visible: String = ends
        .nfc()
        .filter_map(|sign| match sign {
            '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some('\n'),
            '\n' | '\t' => Some(sign),
            _ if sign.is_whitespace() => Some(' '),
            _ => (!sign.is_control() && !is_invisible(sign)).then_some(sign),
        })
        .collect();
    let mut lines: Vec<&str> = visible.lines().map(str::trim_end).collect();
    lines.dedup_by(|next, before| next.is_empty() && before.is_empty());
    lines.join("\n").trim_matches('\n').to_owned()
}

/// A word of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// The word as [`plain`] writes it. An abbreviation has no dots, so "U.S." is `us`.
    pub plain: String,
    /// Where the word is in the text, in bytes.
    pub place: Range<usize>,
    /// A line or a sentence ends before this word. A phrase never crosses it.
    pub starts_sentence: bool,
}

/// Splits a text into words. Numbers keep their separators, and names such as "C++" and "C#" keep their signs.
#[must_use]
pub fn words(text: &str) -> Vec<Word> {
    let letters: Vec<(usize, char)> = text.char_indices().collect();
    let at = |index: usize| letters.get(index).map(|(_, letter)| *letter);
    let place = |index: usize| letters.get(index).map_or(text.len(), |(place, _)| *place);
    let mut found = Vec::new();
    let mut starts_sentence = true;
    let mut index = 0;
    while let Some(letter) = at(index) {
        if !letter.is_alphanumeric() {
            let ends_word = at(index + 1).is_none_or(char::is_whitespace);
            starts_sentence |= matches!(letter, '\n' | '•' | '·' | ';')
                || (matches!(letter, '.' | '?' | '!' | ':') && ends_word);
            index += 1;
            continue;
        }
        let start = index;
        index = end_of_word(&at, index);
        let word = &text[place(start)..place(index)];
        let mut plain = plain(word);
        plain.retain(|letter| {
            letter.is_alphanumeric() || matches!(letter, '+' | '#') || plain_keeps(word, letter)
        });
        found.push(Word {
            plain,
            place: place(start)..place(index),
            starts_sentence: std::mem::take(&mut starts_sentence),
        });
    }
    found
}

/// A number keeps the marks between its digits.
fn plain_keeps(word: &str, letter: char) -> bool {
    matches!(letter, '.' | ',') && word.starts_with(|first: char| first.is_ascii_digit())
}

fn end_of_word(at: &impl Fn(usize) -> Option<char>, start: usize) -> usize {
    let is_letter = |index: usize| {
        at(index).is_some_and(|letter| letter.is_alphanumeric() || is_combining_mark(letter))
    };
    let is_digit = |index: usize| at(index).is_some_and(|letter| letter.is_ascii_digit());
    // "U.S.", "C.V." and "e.g."
    let mut end = start;
    while is_letter(end) && !is_digit(end) && at(end + 1) == Some('.') {
        end += 2;
    }
    if end > start + 2 || (end == start + 2 && is_letter(end) && !is_letter(end + 1)) {
        return if is_letter(end) && !is_letter(end + 1) {
            end + 1
        } else {
            end
        };
    }
    end = start;
    while is_letter(end)
        || (is_digit(end.saturating_sub(1))
            && matches!(at(end), Some('.' | ','))
            && is_digit(end + 1))
    {
        end += 1;
    }
    if end == start + 1 && !is_digit(start) {
        while matches!(at(end), Some('+' | '#')) {
            end += 1;
        }
    }
    end
}

/// A phrase to look for, written in a small language:
///
/// - `work` is that word, and `work*` is any word that starts so.
/// - `(a|b c)` is one of several, and `x?` or `(a|b)?` can be absent.
/// - `(a|b)*` is up to six of them, one after another, or none.
/// - `~` skips up to six words of the same sentence, and `#` is a number.
/// - `^` is the start of the text, and `$` its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase(Vec<Part>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Word(String),
    Prefix(String),
    Number,
    Gap,
    Start,
    End,
    OneOf {
        choices: Vec<Vec<Part>>,
        optional: bool,
    },
}

/// A phrase that cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhraseError {
    /// The phrase.
    pub phrase: String,
    /// What is wrong with it.
    pub reason: &'static str,
}

impl fmt::Display for PhraseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the phrase \"{}\" {}", self.phrase, self.reason)
    }
}

impl std::error::Error for PhraseError {}

impl Phrase {
    /// Reads a phrase.
    ///
    /// # Errors
    ///
    /// Returns an error if a group is not closed, or if a part has no word.
    pub fn parse(phrase: &str) -> Result<Self, PhraseError> {
        let error = |reason| PhraseError {
            phrase: phrase.to_owned(),
            reason,
        };
        let mut letters = phrase.chars().peekable();
        let parts = read_parts(&mut letters, false).map_err(error)?;
        if parts.is_empty() {
            Err(error("is empty"))
        } else {
            Ok(Self(parts))
        }
    }

    /// Returns the first place of the phrase, as a range of words.
    #[must_use]
    pub fn find(&self, words: &[Word]) -> Option<Range<usize>> {
        self.find_from(words, 0)
    }

    /// Returns the first place of the phrase at or after a word.
    #[must_use]
    pub fn find_from(&self, words: &[Word], from: usize) -> Option<Range<usize>> {
        (from..words.len()).find_map(|start| self.at(words, start))
    }

    /// Returns the place of the phrase that begins at a word, if there is one.
    #[must_use]
    pub fn at(&self, words: &[Word], start: usize) -> Option<Range<usize>> {
        let end = match_parts(&self.0, None, words, start, start)?;
        (end > start).then_some(start..end)
    }

    /// Returns every place of the phrase, at most one for each first word. Two places can share words.
    pub fn find_all(&self, words: &[Word]) -> impl Iterator<Item = Range<usize>> {
        (0..words.len()).filter_map(|start| self.at(words, start))
    }
}

type Letters<'a> = std::iter::Peekable<std::str::Chars<'a>>;

fn read_parts(letters: &mut Letters<'_>, in_group: bool) -> Result<Vec<Part>, &'static str> {
    let mut parts = Vec::new();
    while let Some(&letter) = letters.peek() {
        let part = match letter {
            ' ' => {
                letters.next();
                continue;
            }
            '|' | ')' if in_group => break,
            '(' => {
                letters.next();
                let group = read_group(letters)?;
                if letters.next_if_eq(&'*').is_some() {
                    parts.push(repeated(&group));
                    continue;
                }
                group
            }
            '~' | '^' | '$' | '#' => {
                letters.next();
                match letter {
                    '~' => Part::Gap,
                    '^' => Part::Start,
                    '$' => Part::End,
                    _ => Part::Number,
                }
            }
            _ => read_word(letters)?,
        };
        let is_optional = letters.next_if_eq(&'?').is_some();
        parts.push(match part {
            Part::OneOf { choices, .. } => Part::OneOf {
                choices,
                optional: is_optional,
            },
            part if is_optional => Part::OneOf {
                choices: vec![vec![part]],
                optional: true,
            },
            part => part,
        });
    }
    Ok(parts)
}

fn read_group(letters: &mut Letters<'_>) -> Result<Part, &'static str> {
    let mut choices = Vec::new();
    loop {
        choices.push(read_parts(letters, true)?);
        match letters.next() {
            Some('|') => {}
            Some(')') => {
                return Ok(Part::OneOf {
                    choices,
                    optional: false,
                });
            }
            _ => return Err("has a group without an end"),
        }
    }
}

/// A group with a star: the group at most once, and after it the rest of its repeats.
fn repeated(group: &Part) -> Part {
    (0..MOST_REPEATS).fold(
        Part::OneOf {
            choices: Vec::new(),
            optional: true,
        },
        |rest, _| Part::OneOf {
            choices: vec![vec![group.clone(), rest]],
            optional: true,
        },
    )
}

fn read_word(letters: &mut Letters<'_>) -> Result<Part, &'static str> {
    let mut word = String::new();
    while let Some(letter) =
        letters.next_if(|letter| letter.is_alphanumeric() || matches!(letter, '+' | '.' | ','))
    {
        word.push(letter);
    }
    if word.is_empty() {
        return Err("has a sign that is not part of the language");
    }
    let word = plain(&word);
    Ok(if letters.next_if_eq(&'*').is_some() {
        Part::Prefix(word)
    } else {
        Part::Word(word)
    })
}

/// The parts that come after a group, while the matcher is inside of the group.
#[derive(Clone, Copy)]
struct After<'a> {
    parts: &'a [Part],
    then: Option<&'a After<'a>>,
}

/// Returns the end of the first match of all parts from a word on, and of what comes after them. What can be absent is
/// first tried as present, and a gap is as short as it can be.
fn match_parts(
    parts: &[Part],
    after: Option<&After<'_>>,
    words: &[Word],
    start: usize,
    at: usize,
) -> Option<usize> {
    let Some((part, rest)) = parts.split_first() else {
        return match after {
            Some(after) => match_parts(after.parts, after.then, words, start, at),
            None => Some(at),
        };
    };
    let go_on = |at: usize| match_parts(rest, after, words, start, at);
    let next = |is_match: &dyn Fn(&Word) -> bool| {
        let word = words.get(at)?;
        let continues = at == start || !word.starts_sentence;
        (continues && is_match(word)).then(|| go_on(at + 1))?
    };
    match part {
        Part::Word(expected) => next(&|word| word.plain == *expected),
        Part::Prefix(expected) => next(&|word| word.plain.starts_with(expected.as_str())),
        Part::Number => next(&|word| word.plain.starts_with(|first: char| first.is_ascii_digit())),
        Part::Start => (at == 0).then(|| go_on(at))?,
        Part::End => (at == words.len()).then(|| go_on(at))?,
        Part::Gap => (0..=LONGEST_GAP)
            .take_while(|skipped| {
                *skipped == 0
                    || words
                        .get(at + skipped - 1)
                        .is_some_and(|word| !word.starts_sentence || at == start)
            })
            .find_map(|skipped| go_on(at + skipped)),
        Part::OneOf { choices, optional } => {
            let then = After {
                parts: rest,
                then: after,
            };
            choices
                .iter()
                .find_map(|choice| match_parts(choice, Some(&then), words, start, at))
                .or_else(|| optional.then(|| go_on(at))?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_finds_the_start_of_words() {
        let text = comparable("Técnica de Mantenimiento, Mérida");
        for search in ["tecnica", "mant tec", "merida", ""] {
            assert!(has_words(&text, search), "{search}");
        }
        for search in ["ecnica", "tecnica puebla"] {
            assert!(!has_words(&text, search), "{search}");
        }
    }

    fn plain_words(text: &str) -> Vec<String> {
        words(text).into_iter().map(|word| word.plain).collect()
    }

    #[test]
    fn a_pasted_text_gets_one_regular_form() {
        for (text, expected) in [
            ("Uno\r\nDos\rTres\u{2028}Cuatro", "Uno\nDos\nTres\nCuatro"),
            (
                "\n\n Uno \n \n\n\nDos\u{a0}y  tres\n",
                " Uno\n\nDos y  tres",
            ),
            ("Jose\u{301} a\u{200b}b\u{0}\u{e0041}", "José ab"),
            ("", ""),
        ] {
            let once = regular(text);
            assert_eq!(once, expected, "{text:?}");
            assert_eq!(regular(&once), once);
        }
    }

    fn finds(phrase: &str, text: &str) -> bool {
        Phrase::parse(phrase).unwrap().find(&words(text)).is_some()
    }

    #[test]
    fn words_lose_accents_and_case_but_keep_their_place() {
        let text = "¿Cuántos AÑOS, en C++ y C#?";
        let found = words(text);
        assert_eq!(
            plain_words(text),
            ["cuantos", "anos", "en", "c++", "y", "c#"]
        );
        assert_eq!(&text[found[1].place.clone()], "AÑOS");
    }

    #[test]
    fn abbreviations_and_numbers_are_one_word() {
        assert_eq!(plain_words("the U.S. visa"), ["the", "us", "visa"]);
        assert_eq!(plain_words("In the U.K."), ["in", "the", "uk"]);
        assert_eq!(
            plain_words("pay $5,200.50 a day. It"),
            ["pay", "5,200.50", "a", "day", "it"]
        );
        assert_eq!(plain_words("plan B. Then"), ["plan", "b", "then"]);
        assert_eq!(plain_words("15+ years"), ["15", "years"]);
    }

    #[test]
    fn a_phrase_has_prefixes_groups_and_optional_words() {
        assert!(finds(
            "(legally)? authori* to work",
            "Are you authorised to work here?"
        ));
        assert!(finds("(right|entitled) to work", "the RIGHT to work"));
        assert!(!finds("(right|entitled) to work", "the right to leave"));
        assert!(finds("# years", "at least 5 years"));
        assert!(finds("^ city $", "City:"));
        assert!(!finds("^ city $", "Capacity of the city"));
    }

    #[test]
    fn a_gap_stays_in_its_sentence() {
        assert!(finds(
            "require ~ sponsorship",
            "require an employer visa sponsorship"
        ));
        assert!(!finds(
            "require ~ sponsorship",
            "What do you require? No sponsorship"
        ));
        assert!(!finds(
            "require ~ sponsorship",
            "require one two three four five six seven sponsorship"
        ));
    }

    #[test]
    fn a_group_with_a_star_repeats() {
        let phrase = "(the|very same)* city";
        assert!(finds(phrase, "city"));
        assert!(finds(phrase, "the very same the city"));
        let place = Phrase::parse(phrase)
            .unwrap()
            .find(&words("in the the the the the the the city"));
        assert_eq!(place, Some(2..9), "six times at most");
        assert!(!finds("no (a|b)* c", "no a b d c"));
        assert!(
            !finds("no (a|b)* c", "no a. b c"),
            "it stays in its sentence"
        );
    }

    #[test]
    fn a_bad_phrase_is_an_error() {
        for phrase in ["", "(a|b", "a & b"] {
            assert!(Phrase::parse(phrase).is_err(), "{phrase}");
        }
    }
}
