//! What a text is about, as a set of terms that a fact in one language and a job in the other one can share.
//!
//! A term is a concept of `concepts.toml`, or the stem of a word. The words of a family are terms next to the family, so
//! another member of the same family has only a part of what is asked.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use lg_core::profile::Level;
use lg_core::text::{Phrase, PhraseError, Word, words};
use serde::Deserialize;

/// The fewest letters that remain when an ending is removed.
const SHORTEST_STEM: usize = 4;

/// Endings of English and Spanish words, the longest first.
const ENDINGS: [&str; 44] = [
    "aciones", "amiento", "imiento", "adoras", "adores", "iendo", "ments", "acion", "adora",
    "ances", "ieron", "ando", "ador", "ados", "adas", "idos", "idas", "aban", "aron", "ment",
    "ance", "ings", "ions", "ing", "ion", "ado", "ada", "ido", "ida", "aba", "ers", "ies", "ed",
    "es", "er", "ar", "ir", "os", "as", "s", "a", "e", "o", "y",
];

/// What a text is about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Terms(BTreeSet<String>);

impl Terms {
    /// Reads the terms of a text.
    pub(crate) fn of(text: &str) -> Self {
        let words = words(text);
        let mut found = BTreeSet::new();
        let mut in_concept = vec![false; words.len()];
        for concept in &DATA.concepts {
            for phrase in &concept.any {
                let mut from = 0;
                while let Some(place) = phrase.find_from(&words, from) {
                    if concept.kind == Kind::Synonyms {
                        in_concept[place.clone()].fill(true);
                    }
                    from = place.end;
                    found.insert(format!("={}", concept.name));
                }
            }
        }
        for (word, _) in words.iter().zip(in_concept).filter(|(_, is_in)| !is_in) {
            if let Some(stem) = stem(&word.plain) {
                found.insert(stem);
            }
        }
        Self(found)
    }

    /// Adds the terms of another text.
    pub(crate) fn add(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Returns a word without its ending, or nothing for a word that says nothing about a job.
fn stem(plain: &str) -> Option<String> {
    let is_short_number =
        plain.len() < 3 && plain.chars().all(|letter| !letter.is_ascii_alphabetic());
    if is_short_number || DATA.common.contains(plain) {
        return None;
    }
    if plain.chars().any(|letter| letter.is_ascii_digit()) {
        return Some(plain.to_owned());
    }
    let without = ENDINGS
        .iter()
        .filter_map(|ending| plain.strip_suffix(ending))
        .find(|rest| rest.chars().count() >= SHORTEST_STEM);
    Some(without.unwrap_or(plain).to_owned())
}

/// How much each term says. A term that many facts of the person have says little.
pub(crate) struct Weights {
    /// In how many facts each term is.
    facts: BTreeMap<String, usize>,
    /// How many facts there are.
    all: usize,
}

impl Weights {
    pub(crate) fn of<'a>(facts: impl Iterator<Item = &'a Terms>) -> Self {
        let mut weights = Self {
            facts: BTreeMap::new(),
            all: 0,
        };
        for terms in facts {
            weights.all += 1;
            for term in &terms.0 {
                *weights.facts.entry(term.clone()).or_default() += 1;
            }
        }
        weights
    }

    #[expect(clippy::cast_precision_loss, reason = "a profile has few facts")]
    fn weight(&self, term: &str) -> f64 {
        let with = self.facts.get(term).copied().unwrap_or(0);
        (1.0 + (self.all as f64 + 1.0) / (with as f64 + 1.0)).ln()
    }

    fn sum<'a>(&self, terms: impl Iterator<Item = &'a String>) -> f64 {
        terms.map(|term| self.weight(term)).sum()
    }

    /// Returns which part of what is asked the answer has, from 0 to 1.
    pub(crate) fn part(&self, asked: &Terms, answer: &Terms) -> f64 {
        let all = self.sum(asked.0.iter());
        if all <= 0.0 {
            0.0
        } else {
            self.sum(asked.0.intersection(&answer.0)) / all
        }
    }

    /// Returns how close two texts are, from 0 to 1. Unlike [`Self::part`], a long answer about many things is far.
    pub(crate) fn closeness(&self, one: &Terms, other: &Terms) -> f64 {
        let product = self.sum(one.0.iter()) * self.sum(other.0.iter());
        if product <= 0.0 {
            0.0
        } else {
            self.sum(one.0.intersection(&other.0)) / product.sqrt()
        }
    }
}

/// Whether a text asks to know something well, and not only to know it.
pub(crate) fn asks_for_depth(text: &str) -> bool {
    let words = words(text);
    DATA.depth
        .iter()
        .any(|phrase| phrase.find(&words).is_some())
}

/// Whether a requirement offers one thing or another.
pub(crate) fn is_a_choice(text: &str) -> bool {
    text.split(|sign: char| !sign.is_alphanumeric())
        .any(|word| matches!(word.to_lowercase().as_str(), "or" | "o" | "u"))
}

/// A language that a requirement names, with its level.
pub(crate) fn languages(text: &str) -> (Vec<&'static str>, Option<Level>) {
    let words = words(text);
    let is_in = |phrases: &[Phrase], words: &[Word]| {
        phrases.iter().any(|phrase| phrase.find(words).is_some())
    };
    let codes = DATA
        .languages
        .iter()
        .filter(|(_, any)| is_in(any, &words))
        .map(|(code, _)| code.as_str())
        .collect();
    let level = DATA
        .levels
        .iter()
        .find(|(_, any)| is_in(any, &words))
        .map(|(level, _)| *level);
    (codes, level)
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    Data::read(include_str!("concepts.toml")).expect("a test reads the same concepts")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    common: BTreeSet<String>,
    concept: Vec<ConceptFile>,
    language: Vec<LanguageFile>,
    level: Vec<LevelFile>,
    depth: DepthFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConceptFile {
    name: String,
    #[serde(default)]
    kind: Kind,
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DepthFile {
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LanguageFile {
    code: String,
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelFile {
    level: Level,
    any: Vec<String>,
}

/// How the words of a concept relate to each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    /// They mean the same.
    #[default]
    Synonyms,
    /// They are different things of the same sort.
    Family,
}

struct Concept {
    name: String,
    kind: Kind,
    any: Vec<Phrase>,
}

struct Data {
    common: BTreeSet<String>,
    concepts: Vec<Concept>,
    languages: Vec<(String, Vec<Phrase>)>,
    levels: Vec<(Level, Vec<Phrase>)>,
    depth: Vec<Phrase>,
}

impl Data {
    fn read(text: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file: DataFile = toml::from_str(text)?;
        let parse = |any: &[String]| {
            any.iter()
                .map(|text| Phrase::parse(text))
                .collect::<Result<Vec<_>, PhraseError>>()
        };
        Ok(Self {
            common: file.common,
            depth: parse(&file.depth.any)?,
            concepts: file
                .concept
                .into_iter()
                .map(|concept| {
                    let any = parse(&concept.any)?;
                    Ok(Concept {
                        name: concept.name,
                        kind: concept.kind,
                        any,
                    })
                })
                .collect::<Result<_, PhraseError>>()?,
            languages: file
                .language
                .into_iter()
                .map(|language| Ok((language.code, parse(&language.any)?)))
                .collect::<Result<_, PhraseError>>()?,
            levels: file
                .level
                .into_iter()
                .map(|level| Ok((level.level, parse(&level.any)?)))
                .collect::<Result<_, PhraseError>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_concepts_can_be_read() {
        if let Err(error) = Data::read(include_str!("concepts.toml")) {
            panic!("{error}");
        }
    }

    #[test]
    fn two_languages_share_a_concept() {
        let spanish = Terms::of("Capacité a 6 meseros");
        let english = Terms::of("Train new waiters");
        assert!(spanish.0.contains("=train") && english.0.contains("=train"));
    }

    #[test]
    fn forms_of_a_word_have_one_stem() {
        assert_eq!(stem("reviewed"), stem("reviewing"));
        assert_eq!(stem("reviso"), stem("revisaba"));
        assert_eq!(stem("experience"), None);
        assert_eq!(stem("ec0217").as_deref(), Some("ec0217"));
    }

    #[test]
    fn a_requirement_names_its_language_and_level() {
        assert_eq!(languages("Inglés avanzado"), (vec!["en"], Some(Level::C1)));
        assert_eq!(languages("Portuguese"), (vec!["pt"], None));
    }
}
