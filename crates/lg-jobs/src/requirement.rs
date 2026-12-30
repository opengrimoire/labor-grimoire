//! What a posting asks from the candidate. The phrases are data, in `phrases.toml`.
//!
//! The posting is split in parts by its headings, each part in sentences, and each sentence in pieces. A piece is a
//! requirement when its part or its words say so. Nothing here knows the person.

use std::ops::Range;
use std::sync::LazyLock;

use lg_core::text::{Phrase, PhraseError, Word, words};
use serde::{Deserialize, Serialize};

/// The most bytes of a posting that count. Who saves a posting refuses a longer one, so that nothing is lost in silence.
pub const LONGEST_POSTING: usize = 100_000;
/// A longer sentence is a text without punctuation, or one that wants to keep the program busy. It is read in parts.
const LONGEST_SENTENCE: usize = 200;
/// The most words of a heading.
const LONGEST_HEADING: usize = 8;
/// A list of other jobs is only at the end of a page. Before this many words, the same phrase is a menu.
const FEWEST_WORDS_BEFORE_NOISE: usize = 40;
/// The fewest words that a piece keeps when its explanation is cut.
const FEWEST_WORDS_BEFORE_CUT: usize = 3;
/// The most words of a task of a list. The rest of the line gives details.
const LONGEST_TASK: usize = 11;
/// A task that is longer by this many words stays whole.
const FEW_WORDS_MORE: usize = 3;
/// Longer words in parentheses, or after "such as", are an explanation.
const LONGEST_ASIDE: usize = 5;
/// An "and" without a comma joins two requirements only when both have at least this many words.
const FEWEST_WORDS_OF_A_SIDE: usize = 3;
/// The fewest words of the first of two things to do.
const FEWEST_WORDS_OF_A_TASK: usize = 2;
/// A cue after this many words of a task belongs to its details.
const LAST_PLACE_OF_A_CUE: usize = 2;
/// An introduction has at most this many words before it.
const LAST_PLACE_OF_A_LEAD: usize = 6;
/// The fewest words of a thing to do that prose names without a verb for the person.
const FEWEST_WORDS_IN_PROSE: usize = 4;

/// Whether a requirement can be checked with yes or no.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// Shifts, days, hours and availability.
    Schedule,
    /// Where the work is, travel, and moving.
    Place,
    /// Permission to work.
    Permission,
    /// A level of a language.
    Language,
    /// A license to drive or to practice.
    License,
    /// A degree or a level of studies.
    Education,
    /// A number of years.
    Years,
    /// An age.
    Age,
    /// A gender.
    Gender,
}

/// How much the employer wants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    /// The posting asks for it.
    Required,
    /// The posting says that it is an advantage.
    Wanted,
}

/// Something that the posting asks from the candidate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Requirement {
    /// Its exact words in the posting, as a range of bytes.
    pub place: Range<usize>,
    /// What can be checked with yes or no, or nothing for a skill or a task.
    pub condition: Option<Condition>,
    /// How much the employer wants it.
    pub weight: Weight,
}

impl Requirement {
    /// Its words, or nothing when the place does not belong to this posting.
    #[must_use]
    pub fn words<'a>(&self, posting: &'a str) -> &'a str {
        posting.get(self.place.clone()).unwrap_or_default()
    }
}

/// A part of a posting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Part {
    /// Before the first heading, or in a posting without headings.
    #[serde(skip)]
    Unknown,
    About,
    Duties,
    Requirements,
    Wanted,
    Offer,
    Process,
    /// Other jobs and menus after the posting.
    Noise,
}

/// How the sentence is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// The first sentence of an item of a list.
    Item,
    /// What follows a heading in the same line, such as "Tasks: files, calls and mail".
    Inline,
    /// Any other sentence.
    Prose,
}

/// Returns what a posting asks, in the order of the text. It reads only the first [`LONGEST_POSTING`] bytes.
#[must_use]
pub fn requirements(posting: &str) -> Vec<Requirement> {
    let mut found = Vec::new();
    let mut part = Part::Unknown;
    for line in body(posting) {
        if let Some(next) = line.heading {
            part = next;
            continue;
        }
        let mut part_here = part;
        let mut shape = if line.is_item {
            Shape::Item
        } else {
            Shape::Prose
        };
        for sentence in sentences(&line.words) {
            let after = sentence
                .last()
                .map_or("", |word| &posting[word.place.end..line.place.end]);
            if after.trim_start().starts_with(':')
                && sentence.len() <= LONGEST_HEADING
                && let Some(next) = RULES.part(sentence)
            {
                part_here = next;
                shape = Shape::Inline;
                continue;
            }
            RULES.read_sentence(posting, sentence, part_here, shape, &mut found);
            shape = Shape::Prose;
        }
    }
    found
}

/// Returns what can be checked with yes or no in the words of a requirement.
pub(crate) fn condition_of(words: &str) -> Option<Condition> {
    RULES.condition(&words_at(words, 0..words.len()))
}

/// A line with words.
pub(crate) struct BodyLine {
    /// The text after the mark of the item.
    pub(crate) place: Range<usize>,
    is_item: bool,
    pub(crate) words: Vec<Word>,
    /// The part that the line starts, when the whole line is a heading.
    pub(crate) heading: Option<Part>,
}

/// Returns the lines of the posting, without the other jobs and menus after it. It reads only the first
/// [`LONGEST_POSTING`] bytes.
pub(crate) fn body(posting: &str) -> Vec<BodyLine> {
    let posting = &posting[..posting.floor_char_boundary(LONGEST_POSTING)];
    let mut words_before = 0;
    let mut found = Vec::new();
    for line in lines(posting) {
        let words = words_at(posting, line.place.clone());
        if words.is_empty() {
            continue;
        }
        words_before += words.len();
        let heading = (!line.is_item)
            .then(|| RULES.heading(posting, &line, &words))
            .flatten()
            .filter(|next| *next != Part::Noise || words_before > FEWEST_WORDS_BEFORE_NOISE);
        if heading == Some(Part::Noise) {
            break;
        }
        found.push(BodyLine {
            place: line.place,
            is_item: line.is_item,
            words,
            heading,
        });
    }
    found
}

struct Line {
    /// The text after the mark of the item.
    place: Range<usize>,
    /// Whether it starts with a mark, such as a bullet or a check.
    is_item: bool,
}

fn lines(posting: &str) -> impl Iterator<Item = Line> {
    let mut start = 0;
    posting.split_inclusive('\n').map(move |line| {
        let from = start;
        start += line.len();
        let text = line.trim_end();
        let mark = text
            .find(|letter: char| letter.is_alphanumeric())
            .unwrap_or(text.len());
        let is_item = text[..mark]
            .trim()
            .chars()
            .next()
            .is_some_and(|first| !matches!(first, '[' | '(' | '"' | '¿' | '¡' | '$' | '#'));
        Line {
            place: from + mark..from + text.len(),
            is_item,
        }
    })
}

/// Splits a part of the text in words, with their places in the whole text.
pub(crate) fn words_at(posting: &str, place: Range<usize>) -> Vec<Word> {
    let mut found = words(&posting[place.clone()]);
    for word in &mut found {
        word.place = word.place.start + place.start..word.place.end + place.start;
        // People write so in groups and messages.
        if word.plain == "q" {
            "que".clone_into(&mut word.plain);
        }
    }
    found
}

pub(crate) fn sentences(words: &[Word]) -> impl Iterator<Item = &[Word]> {
    words
        .chunk_by(|_, next| !next.starts_sentence)
        .flat_map(|sentence| sentence.chunks(LONGEST_SENTENCE))
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    Rules::read_data(include_str!("phrases.toml")).expect("a test reads the same rules")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    heading: Vec<HeadingFile>,
    cue: PhrasesFile,
    duty: PhrasesFile,
    benefit: PhrasesFile,
    lead: PhrasesFile,
    wanted: PhrasesFile,
    trail: PhrasesFile,
    open_end: PhrasesFile,
    terms: PhrasesFile,
    cut: PhrasesFile,
    example: PhrasesFile,
    aside: PhrasesFile,
    continues: PhrasesFile,
    condition: Vec<ConditionFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeadingFile {
    part: Part,
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConditionFile {
    is: Condition,
    any: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhrasesFile {
    any: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
}

struct Phrases {
    any: Vec<Phrase>,
    unless: Vec<Phrase>,
}

fn is_in(phrases: &[Phrase], words: &[Word]) -> bool {
    phrases.iter().any(|phrase| phrase.find(words).is_some())
}

impl Phrases {
    fn read(any: &[String], unless: &[String]) -> Result<Self, PhraseError> {
        let parse = |texts: &[String]| {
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

    fn matches(&self, words: &[Word]) -> bool {
        is_in(&self.any, words) && !is_in(&self.unless, words)
    }

    /// Whether a match begins at the first word.
    fn starts(&self, words: &[Word]) -> bool {
        self.is_first(words) && !is_in(&self.unless, words)
    }

    /// The same without the exceptions.
    fn is_first(&self, words: &[Word]) -> bool {
        self.any.iter().any(|phrase| phrase.at(words, 0).is_some())
    }

    /// Returns the first word of the first match at or after a word.
    fn first_from(&self, words: &[Word], from: usize) -> Option<usize> {
        self.any
            .iter()
            .filter_map(|phrase| phrase.find_from(words, from))
            .map(|place| place.start)
            .min()
    }

    /// Returns the end of the introduction, or 0 without one.
    fn end_of_lead(&self, words: &[Word]) -> usize {
        self.any
            .iter()
            .filter_map(|phrase| phrase.find(words))
            .filter(|place| place.start <= LAST_PLACE_OF_A_LEAD && place.end < words.len())
            .map(|place| place.end)
            .max()
            .unwrap_or(0)
    }
}

struct Rules {
    headings: Vec<(Part, Phrases)>,
    cue: Phrases,
    duty: Phrases,
    benefit: Phrases,
    lead: Phrases,
    wanted: Phrases,
    /// Words at the end of a requirement that only say its weight.
    trail: Phrases,
    open_end: Phrases,
    /// When and where the work is. These count in any part.
    terms: Phrases,
    cut: Phrases,
    example: Phrases,
    aside: Phrases,
    continues: Phrases,
    conditions: Vec<(Condition, Phrases)>,
}

impl Rules {
    fn read_data(text: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file: RulesFile = toml::from_str(text)?;
        let read = |phrases: &PhrasesFile| Phrases::read(&phrases.any, &phrases.unless);
        Ok(Self {
            headings: file
                .heading
                .iter()
                .map(|heading| Ok((heading.part, Phrases::read(&heading.any, &[])?)))
                .collect::<Result<_, PhraseError>>()?,
            cue: read(&file.cue)?,
            duty: read(&file.duty)?,
            benefit: read(&file.benefit)?,
            lead: read(&file.lead)?,
            wanted: read(&file.wanted)?,
            trail: read(&file.trail)?,
            open_end: read(&file.open_end)?,
            terms: read(&file.terms)?,
            cut: read(&file.cut)?,
            example: read(&file.example)?,
            aside: read(&file.aside)?,
            continues: read(&file.continues)?,
            conditions: file
                .condition
                .iter()
                .map(|condition| {
                    let phrases = Phrases::read(&condition.any, &condition.unless)?;
                    Ok((condition.is, phrases))
                })
                .collect::<Result<_, PhraseError>>()?,
        })
    }

    fn part(&self, words: &[Word]) -> Option<Part> {
        self.headings
            .iter()
            .find(|(_, phrases)| phrases.matches(words))
            .map(|(part, _)| *part)
    }

    /// Returns the part that a line starts, when the whole line is a heading.
    fn heading(&self, posting: &str, line: &Line, words: &[Word]) -> Option<Part> {
        let text = &posting[line.place.clone()];
        let is_short = words.len() <= LONGEST_HEADING && !text.ends_with(['.', ',', ';']);
        is_short.then(|| self.part(words))?
    }

    fn condition(&self, words: &[Word]) -> Option<Condition> {
        self.conditions
            .iter()
            .find(|(_, phrases)| phrases.matches(words))
            .map(|(condition, _)| *condition)
    }

    fn read_sentence(
        &self,
        posting: &str,
        sentence: &[Word],
        part: Part,
        shape: Shape,
        found: &mut Vec<Requirement>,
    ) {
        if is_in(&self.cue.unless, sentence) || self.benefit.matches(sentence) {
            return;
        }
        let is_list = shape != Shape::Prose;
        let first_cue = self.cue.first_from(sentence, 0);
        let is_duty = self.duty.matches(sentence);
        let is_asked = match part {
            Part::About | Part::Offer => self.terms.matches(sentence),
            Part::Process | Part::Noise => false,
            Part::Requirements | Part::Wanted => is_list || first_cue.is_some(),
            Part::Duties | Part::Unknown => is_list || first_cue.is_some() || is_duty,
        };
        if !is_asked {
            return;
        }
        let is_task = part == Part::Duties
            && shape == Shape::Item
            && first_cue.is_none_or(|place| place > LAST_PLACE_OF_A_CUE);
        if is_task {
            let end = self.end_of_task(posting, sentence);
            let weight = if self.wanted.matches(sentence) {
                Weight::Wanted
            } else {
                Weight::Required
            };
            self.add(posting, sentence, end, weight, found);
            return;
        }
        let pieces = self.pieces(posting, sentence);
        let is_all_wanted = part == Part::Wanted
            || self
                .wanted
                .first_from(sentence, 0)
                .is_some_and(|place| place == 0 || pieces.len() == 1);
        let is_only_duty = !is_list && first_cue.is_none() && is_duty;
        let mut has_started = is_list || matches!(part, Part::Requirements | Part::Wanted);
        let mut is_aside = false;
        for piece in pieces {
            let is_asking = self.cue.matches(piece) || self.duty.matches(piece);
            let is_short = piece.len() < FEWEST_WORDS_IN_PROSE;
            has_started |= is_asking;
            // The short pieces after an explanation are a part of it.
            is_aside = self.aside.starts(piece) || (is_aside && !is_asking && is_short);
            let is_detail = is_only_duty && !is_asking && is_short && !is_infinitive(&piece[0]);
            if !has_started || is_aside || is_detail {
                continue;
            }
            let piece_after = &piece[self.lead.end_of_lead(piece)..];
            if self.aside.starts(piece_after) {
                is_aside = true;
                continue;
            }
            let end = self.end(posting, piece_after);
            let weight = if is_all_wanted || self.wanted.matches(piece) {
                Weight::Wanted
            } else {
                Weight::Required
            };
            self.add(posting, piece_after, end, weight, found);
        }
    }

    /// Adds the words before `end`.
    fn add(
        &self,
        posting: &str,
        words: &[Word],
        end: usize,
        weight: Weight,
        found: &mut Vec<Requirement>,
    ) {
        let mut kept = &words[..end];
        // Only a cut leaves a word such as "of" at the end. In "type A", the last word belongs to the name.
        while end < words.len()
            && let [before @ .., last] = kept
            && self.open_end.matches(std::slice::from_ref(last))
        {
            kept = before;
        }
        if let (Some(first), Some(last)) = (kept.first(), kept.last()) {
            found.push(Requirement {
                place: first.place.start..closed(posting, first.place.start, last.place.end),
                condition: self.condition(kept),
                weight,
            });
        }
    }

    /// Returns where the requirement ends and its explanation begins.
    fn end(&self, posting: &str, piece: &[Word]) -> usize {
        let cut = self.cut.first_from(piece, FEWEST_WORDS_BEFORE_CUT);
        let example = self
            .example
            .first_from(piece, 1)
            .filter(|index| piece.len() - index > LONGEST_ASIDE);
        let trail = self.trail.first_from(piece, 1);
        let has_sign = |index: usize, sign: char| {
            posting[piece[index - 1].place.end..piece[index].place.start].contains(sign)
        };
        let aside = (1..piece.len())
            .find(|index| has_sign(*index, '('))
            .filter(|open| {
                let close = (open + 1..piece.len()).find(|index| has_sign(*index, ')'));
                close.unwrap_or(piece.len()) - open > LONGEST_ASIDE
            });
        [cut, example, trail, aside]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(piece.len())
    }

    /// Returns where the first thing to do of a line ends. A line often adds a second one, or details.
    fn end_of_task(&self, posting: &str, sentence: &[Word]) -> usize {
        let whole = self.end(posting, sentence);
        let end = if whole <= LONGEST_TASK + FEW_WORDS_MORE {
            whole
        } else {
            LONGEST_TASK
        };
        let is_next = |index: &usize| {
            let rest = &sentence[*index..];
            let before = &posting[sentence[index - 1].place.end..rest[0].place.start];
            let has_verb = rest.get(1).is_some_and(is_infinitive);
            (before.contains(',') && words_to_comma(posting, rest) >= FEWEST_WORDS_OF_A_SIDE)
                || (rest[0].plain == "y" && has_verb)
                || (rest[0].plain == "and" && rest.len() > FEWEST_WORDS_OF_A_SIDE)
        };
        (FEWEST_WORDS_OF_A_TASK..end).find(is_next).unwrap_or(end)
    }

    /// Splits a sentence at the commas and at the "and" of a list. What is in parentheses stays with the words before
    /// it, and so does a piece that only continues the one before.
    fn pieces<'a>(&self, posting: &str, sentence: &'a [Word]) -> Vec<&'a [Word]> {
        let mut starts = vec![0];
        let mut depth = 0_i32;
        let mut has_comma = false;
        for index in 1..sentence.len() {
            let between = &posting[sentence[index - 1].place.end..sentence[index].place.start];
            for letter in between.chars() {
                depth += match letter {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
            }
            if depth > 0 {
                continue;
            }
            let before = &sentence[starts.last().copied().unwrap_or(0)..index];
            let rest = &sentence[index..];
            let is_joined = is_and(posting, rest);
            let is_divided = between.contains([',', '|']) || between.contains(" - ");
            if !is_joined && !is_divided {
                continue;
            }
            let after = &rest[usize::from(is_joined)..];
            let next = &after[..words_to_comma(posting, after)];
            let continues = self.continues.starts(after)
                && !self.cue.matches(next)
                && self.condition(next).is_none();
            let is_split = if is_divided {
                has_comma = true;
                !continues && !leads_to_choice(posting, rest)
            } else {
                let has_name = posting[after[0].place.clone()]
                    .chars()
                    .take(2)
                    .all(char::is_uppercase);
                let has_two_sides =
                    before.len() >= FEWEST_WORDS_OF_A_SIDE && next.len() >= FEWEST_WORDS_OF_A_SIDE;
                let has_new_cue = before.len() >= FEWEST_WORDS_OF_A_TASK
                    && self.condition(before).is_none()
                    && self.cue.is_first(next);
                has_name || (!continues && (has_comma || has_two_sides || has_new_cue))
            };
            if is_split && !self.is_same_schedule(before, next) {
                starts.push(index);
            }
        }
        starts.push(sentence.len());
        starts
            .windows(2)
            .map(|ends| {
                let piece = &sentence[ends[0]..ends[1]];
                &piece[usize::from(is_and(posting, piece))..]
            })
            .collect()
    }

    /// Whether the next words only add hours to a schedule, as in "Monday to Friday, 9 to 6".
    fn is_same_schedule(&self, before: &[Word], after: &[Word]) -> bool {
        /// The number can have a word before it, as in "from 9 to 6".
        const FIRST_WORDS: usize = 2;
        let is_schedule = |words: &[Word]| self.condition(words) == Some(Condition::Schedule);
        let has_hours = after
            .iter()
            .take(FIRST_WORDS)
            .any(|word| word.plain.starts_with(|first: char| first.is_ascii_digit()));
        has_hours && is_schedule(before) && is_schedule(after)
    }
}

/// Returns the end with the closing parenthesis, when the words opened one and only signs stand before its end.
fn closed(posting: &str, start: usize, end: usize) -> usize {
    let said = &posting[start..end];
    let is_open = said.rfind('(') > said.rfind(')');
    let after = &posting[end..];
    let next = after.find(|letter: char| !matches!(letter, '.' | ' ' | '%' | '+'));
    match next {
        Some(at) if is_open && after[at..].starts_with(')') => end + at + 1,
        _ => end,
    }
}

/// Whether the first word is an "and" with something after it. The first letter of "e-mails" is not one.
fn is_and(posting: &str, words: &[Word]) -> bool {
    words.len() > 1
        && matches!(words[0].plain.as_str(), "and" | "y" | "e")
        && posting[words[0].place.end..words[1].place.start].starts_with(char::is_whitespace)
}

/// Whether a word looks like the infinitive of a Spanish verb, which begins most tasks in Spanish.
fn is_infinitive(word: &Word) -> bool {
    /// Shorter words, such as "por", are not clear.
    const SHORTEST: usize = 4;
    let stem = ["se", "los", "las", "lo", "la", "te", "nos"]
        .iter()
        .filter_map(|ending| word.plain.strip_suffix(ending))
        .find(|stem| stem.ends_with('r'))
        .unwrap_or(&word.plain);
    stem.len() >= SHORTEST
        && ["ar", "er", "ir"]
            .iter()
            .any(|ending| stem.ends_with(ending))
}

/// Returns how many words there are before the next comma.
fn words_to_comma(posting: &str, words: &[Word]) -> usize {
    (1..words.len())
        .find(|index| posting[words[index - 1].place.end..words[*index].place.start].contains(','))
        .unwrap_or(words.len())
}

/// Whether a list such as "finance, business or law" goes on until its "or".
fn leads_to_choice(posting: &str, rest: &[Word]) -> bool {
    /// More words than this in one place of the list are a new thought.
    const LONGEST_CHOICE: usize = 3;
    let mut since_comma = 0;
    for (index, word) in rest.iter().enumerate() {
        if matches!(word.plain.as_str(), "or" | "o" | "u") {
            return true;
        }
        let has_comma =
            index > 0 && posting[rest[index - 1].place.end..word.place.start].contains(',');
        since_comma = if has_comma { 1 } else { since_comma + 1 };
        if since_comma > LONGEST_CHOICE {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn found(posting: &str) -> Vec<(&str, Option<Condition>, Weight)> {
        requirements(posting)
            .into_iter()
            .map(|found| (&posting[found.place], found.condition, found.weight))
            .collect()
    }

    #[test]
    fn the_rules_can_be_read() {
        if let Err(error) = Rules::read_data(include_str!("phrases.toml")) {
            panic!("{error}");
        }
    }

    #[test]
    fn a_list_gives_each_thing_alone() {
        let posting = "Requisitos:\n- Excel, SAP y buen inglés\nOfrecemos:\n- Vales y seguro";
        assert_eq!(
            found(posting),
            [
                ("Excel", None, Weight::Required),
                ("SAP", None, Weight::Required),
                ("buen inglés", Some(Condition::Language), Weight::Required),
            ]
        );
    }

    #[test]
    fn a_heading_makes_its_list_wanted() {
        let posting = "What we are looking for\n- Two years in a kitchen\n\nNice to have\n- Forklift training";
        assert_eq!(
            found(posting),
            [
                (
                    "Two years in a kitchen",
                    Some(Condition::Years),
                    Weight::Required
                ),
                ("Forklift training", None, Weight::Wanted),
            ]
        );
    }

    #[test]
    fn a_choice_is_one_requirement() {
        let posting = "Requirements\n- Degree in finance, business or law";
        assert_eq!(found(posting).len(), 1);
    }

    #[test]
    fn a_requirement_does_not_end_in_the_middle_of_a_phrase() {
        let words = |posting| -> Vec<&str> {
            found(posting)
                .into_iter()
                .map(|(words, ..)| words)
                .collect()
        };
        assert_eq!(
            words(
                "Requisitos:\n- Título de Enfermería (no pasantes, no nivel técnico).\n- Licencia de conducir tipo A"
            ),
            [
                "Título de Enfermería (no pasantes, no nivel técnico)",
                "Licencia de conducir tipo A"
            ]
        );
        assert_eq!(
            words(
                "Funciones:\n- Realizar el enlace de turno y los registros clínicos conforme a la NOM-004."
            ),
            ["Realizar el enlace de turno y los registros clínicos conforme a la NOM-004"]
        );
        assert_eq!(
            words(
                "Responsibilities:\n- Plan the weekly stock of the store with the managers of the other two buildings and their teams"
            ),
            ["Plan the weekly stock of the store with the managers"]
        );
    }

    #[test]
    fn a_shift_given_to_the_next_team_and_a_travel_are_not_a_schedule() {
        let schedule = |line: &str| found(&format!("Funciones:\n- {line}"))[0].1;
        assert_eq!(schedule("Realizar el enlace de turno"), None);
        assert_eq!(schedule("Entrega y recepción de turno por escrito"), None);
        assert_eq!(schedule("Lead the shift handover"), None);
        assert_eq!(
            schedule("Disponibilidad para viajar"),
            Some(Condition::Place)
        );
        assert_eq!(
            schedule("Cubrir el turno nocturno"),
            Some(Condition::Schedule)
        );
    }

    #[test]
    fn a_hostile_posting_does_not_keep_the_program_busy() {
        /// Far more than a slow machine needs, and far less than what a scan of each rest took.
        const LONGEST_WAIT: Duration = Duration::from_mins(1);
        let start = Instant::now();
        for piece in ["experiencia y ", "and experience ", "9, ", "ñ (", "years\n"] {
            let posting = format!(
                "Requisitos\n{}",
                piece.repeat(2 * LONGEST_POSTING / piece.len())
            );
            for requirement in requirements(&posting) {
                assert!(requirement.place.end <= LONGEST_POSTING);
            }
        }
        assert!(start.elapsed() < LONGEST_WAIT, "{:?}", start.elapsed());
    }

    #[test]
    fn a_text_without_requirements_gives_none() {
        assert!(found("Somos una empresa familiar.\n\nOfrecemos\n- Buen ambiente").is_empty());
        assert!(found("").is_empty());
    }
}
