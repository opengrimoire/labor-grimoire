//! Signs in a posting that a person should know before they answer: what scams ask for, and limits on who can apply.
//! The phrases are data, in `warnings.toml`.
//!
//! A sign says that the words are there. It never says that the job is a scam or that the employer breaks a law, and
//! a posting without signs is not a safe one.

use std::ops::Range;
use std::sync::LazyLock;

use lg_core::text::{Phrase, PhraseError, Word};
use serde::{Deserialize, Serialize};

use crate::job::About;
use crate::requirement::{body, sentences, words_at};

/// A label with at most this many words belongs to the value after its colon, as in "Sexo: femenino".
const LONGEST_LABEL: usize = 4;
/// Smaller numbers are years of experience, or the ages of children.
const FIRST_AGE: u32 = 15;
/// Larger numbers are not ages of people who work.
const LAST_AGE: u32 = 80;
/// The law itself asks for this age for some work, so asking for it, or for less, limits nobody.
const LARGEST_LEGAL_MINIMUM: u32 = 21;

/// What the words ask or offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    /// The candidate pays to get the job or to start.
    Fee,
    /// The candidate moves money or packages of others through their own account or address.
    MoveMoney,
    /// Bank data, passwords or a photo of an ID before there is a contract.
    BankData,
    /// High pay for very little or vague work.
    EasyMoney,
    /// Only some ages.
    Age,
    /// Only one gender.
    Gender,
    /// Only people who are single, married or without children.
    MaritalStatus,
    /// Only people who are not pregnant.
    Pregnancy,
    /// Only people without a disability or an illness.
    Health,
    /// Only one religion.
    Religion,
    /// Only one nationality or ethnic origin.
    Origin,
}

impl Sign {
    /// Whether scams ask for it. The others limit who can apply.
    #[must_use]
    pub const fn is_of_scams(self) -> bool {
        matches!(
            self,
            Self::Fee | Self::MoveMoney | Self::BankData | Self::EasyMoney
        )
    }
}

/// A sign and the first words that show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// What the words ask or offer.
    pub sign: Sign,
    /// The exact words in the posting, as a range of bytes.
    pub place: Range<usize>,
}

/// A place with its own labor law, which the app can cite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    /// Mexico.
    Mexico,
}

impl Region {
    /// The country, as two letters of ISO 3166.
    #[must_use]
    pub const fn country(self) -> &'static str {
        match self {
            Self::Mexico => "MX",
        }
    }
}

/// Returns the signs of a posting in the order of the text, each one once.
#[must_use]
pub fn warnings(posting: &str) -> Vec<Warning> {
    let mut found: Vec<Warning> = Vec::new();
    for line in body(posting) {
        for sentence in with_labels(posting, &line.words) {
            for rule in &RULES.signs {
                if found.iter().any(|one| one.sign == rule.sign) {
                    continue;
                }
                if let Some(words) = rule.find(&sentence) {
                    found.push(Warning {
                        sign: rule.sign,
                        place: sentence[words.start].place.start..sentence[words.end - 1].place.end,
                    });
                }
            }
        }
    }
    found.sort_by_key(|one| (one.place.start, one.sign));
    found
}

/// Returns the region of a job when its place or its posting leaves no doubt. A language, a currency sign or a name
/// that several countries share is not enough.
#[must_use]
pub fn region(about: &About, posting: &str) -> Option<Region> {
    let names = |rule: &RegionRule, text: &str| {
        let words = words_at(text, 0..text.len());
        sentences(&words).any(|sentence| finds(&rule.any, &rule.unless, sentence).is_some())
    };
    RULES
        .regions
        .iter()
        .find(|rule| {
            let place = &about.place;
            let words = words_at(place, 0..place.len());
            finds(&rule.place, &rule.unless, &words).is_some()
                || names(rule, place)
                || body(posting)
                    .iter()
                    .any(|line| names(rule, &posting[line.place.clone()]))
        })
        .map(|rule| rule.region)
}

/// The sentences of a line. A short label and the value after its colon are one sentence.
fn with_labels(posting: &str, line: &[Word]) -> Vec<Vec<Word>> {
    let mut found: Vec<Vec<Word>> = Vec::new();
    let mut is_label = false;
    for sentence in sentences(line) {
        match found.last_mut() {
            Some(label) if is_label => {
                let value = label.len();
                label.extend_from_slice(sentence);
                // Otherwise no phrase would go from the label to its value.
                label[value].starts_sentence = false;
            }
            _ => found.push(sentence.to_vec()),
        }
        let end = sentence.last().map_or(posting.len(), |word| word.place.end);
        is_label = sentence.len() <= LONGEST_LABEL && posting[end..].trim_start().starts_with(':');
    }
    found
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    Rules::read_data(include_str!("warnings.toml")).expect("a test reads the same rules")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    /// Sentences that warn about scams.
    notice: Vec<String>,
    /// Sentences that say that everybody can apply.
    open: Vec<String>,
    sign: Vec<SignFile>,
    region: Vec<RegionFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignFile {
    is: Sign,
    any: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
    #[serde(default)]
    silent: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionFile {
    is: Region,
    any: Vec<String>,
    place: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
}

struct Rules {
    notice: Vec<Phrase>,
    open: Vec<Phrase>,
    signs: Vec<SignRule>,
    regions: Vec<RegionRule>,
}

struct SignRule {
    sign: Sign,
    any: Vec<Phrase>,
    /// What a match shares no word with.
    unless: Vec<Phrase>,
    /// What a sentence with the sign never has.
    silent: Vec<Phrase>,
}

struct RegionRule {
    region: Region,
    any: Vec<Phrase>,
    /// Phrases that count only in the place of the job.
    place: Vec<Phrase>,
    unless: Vec<Phrase>,
}

impl Rules {
    fn read_data(file: &str) -> Result<Self, String> {
        let file: RulesFile = toml::from_str(file).map_err(|error| error.to_string())?;
        let phrases = |texts: &[String]| {
            texts
                .iter()
                .map(|text| Phrase::parse(text))
                .collect::<Result<Vec<_>, PhraseError>>()
                .map_err(|error| error.to_string())
        };
        Ok(Self {
            notice: phrases(&file.notice)?,
            open: phrases(&file.open)?,
            signs: file
                .sign
                .iter()
                .map(|rule| {
                    Ok(SignRule {
                        sign: rule.is,
                        any: phrases(&rule.any)?,
                        unless: phrases(&rule.unless)?,
                        silent: phrases(&rule.silent)?,
                    })
                })
                .collect::<Result<_, String>>()?,
            regions: file
                .region
                .iter()
                .map(|rule| {
                    Ok(RegionRule {
                        region: rule.is,
                        any: phrases(&rule.any)?,
                        place: phrases(&rule.place)?,
                        unless: phrases(&rule.unless)?,
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }
}

impl SignRule {
    /// Returns the first place of the sign, as a range of words. What silences the sentence is checked last, because
    /// most sentences have no sign.
    fn find(&self, words: &[Word]) -> Option<Range<usize>> {
        let is_age =
            |place: &Range<usize>| self.sign != Sign::Age || limits_ages(&words[place.clone()]);
        let place = places(&self.any, &self.unless, words)
            .into_iter()
            .filter(is_age)
            .min_by_key(|place| place.start)?;
        let kind = if self.sign.is_of_scams() {
            &RULES.notice
        } else {
            &RULES.open
        };
        (!is_in(kind, words) && !is_in(&self.silent, words)).then_some(place)
    }
}

fn is_in(phrases: &[Phrase], words: &[Word]) -> bool {
    phrases.iter().any(|phrase| phrase.find(words).is_some())
}

/// The places of the phrases that share no word with an exception.
fn places(any: &[Phrase], unless: &[Phrase], words: &[Word]) -> Vec<Range<usize>> {
    let all = |phrases: &[Phrase]| -> Vec<Range<usize>> {
        phrases
            .iter()
            .flat_map(|phrase| phrase.find_all(words))
            .collect()
    };
    let mut found = all(any);
    if !found.is_empty() {
        let except = all(unless);
        found.retain(|place| {
            !except
                .iter()
                .any(|other| other.start < place.end && place.start < other.end)
        });
    }
    found
}

fn finds(any: &[Phrase], unless: &[Phrase], words: &[Word]) -> Option<Range<usize>> {
    places(any, unless, words).into_iter().next()
}

/// Whether the numbers of some words are ages that leave out people who can work. Words without a number, such as
/// "only young people", do.
fn limits_ages(words: &[Word]) -> bool {
    let numbers: Vec<Option<u32>> = words
        .iter()
        .filter(|word| word.plain.starts_with(|first: char| first.is_ascii_digit()))
        .map(|word| word.plain.parse().ok())
        .collect();
    let are_ages = numbers
        .iter()
        .all(|number| number.is_some_and(|number| (FIRST_AGE..=LAST_AGE).contains(&number)));
    let limits = |number: &Option<u32>| number.is_some_and(|number| number > LARGEST_LEGAL_MINIMUM);
    numbers.is_empty() || (are_ages && numbers.iter().any(limits))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use jiff::civil::Date;

    use super::*;
    use crate::job::Job;

    fn signs(posting: &str) -> Vec<(Sign, &str)> {
        warnings(posting)
            .into_iter()
            .map(|one| (one.sign, &posting[one.place]))
            .collect()
    }

    fn region_of(posting: &str) -> Option<Region> {
        region(
            &Job::read(posting, Date::constant(2026, 1, 1)).about,
            posting,
        )
    }

    #[test]
    fn the_rules_can_be_read() {
        Rules::read_data(include_str!("warnings.toml")).unwrap();
    }

    #[test]
    fn a_sign_has_its_exact_words() {
        let posting =
            "Cajera\nSe solicita mujer de 18 a 28 años.\nDeposita $500 para apartar tu lugar.";
        assert_eq!(
            signs(posting),
            [
                (Sign::Gender, "Se solicita mujer"),
                (Sign::Age, "de 18 a 28 años"),
                (Sign::Fee, "Deposita $500 para apartar"),
            ]
        );
    }

    #[test]
    fn a_label_and_its_value_are_read_together() {
        assert_eq!(signs("Sexo: femenino"), [(Sign::Gender, "Sexo: femenino")]);
        assert_eq!(signs("Edad: 20 a 35"), [(Sign::Age, "Edad: 20 a 35")]);
        assert_eq!(signs("Edad: indistinta"), []);
        assert_eq!(signs("Sexo: indistinto"), []);
    }

    #[test]
    fn the_first_place_of_a_sign_is_enough() {
        let posting = "Only women.\nWomen only, please.";
        assert_eq!(signs(posting), [(Sign::Gender, "Only women")]);
    }

    #[test]
    fn a_minimum_that_the_law_asks_for_limits_nobody() {
        for posting in [
            "You must be 21 years old to serve alcohol.",
            "Mayor de 18 años",
            "3 a 5 años de experiencia",
            "Kids from 5 to 12 years old",
            "La empresa tiene 40 años de historia",
        ] {
            assert_eq!(signs(posting), [], "{posting}");
        }
    }

    #[test]
    fn a_notice_about_scams_has_no_sign_of_one() {
        for posting in [
            "We never ask candidates to pay for training.",
            "La empresa cubre el costo del uniforme.",
            "El proceso no tiene ningún costo ni cuota de inscripción.",
            "Tu sueldo se deposita cada quincena en tu cuenta de nómina.",
        ] {
            assert_eq!(signs(posting), [], "{posting}");
        }
    }

    #[test]
    fn a_kind_sentence_silences_only_itself() {
        assert_eq!(
            signs("No es fraude. Deposita $500 para apartar tu lugar."),
            [(Sign::Fee, "Deposita $500 para apartar")]
        );
        assert_eq!(
            signs("No importa si no tienes experiencia! mujer de preferencia"),
            [(Sign::Gender, "mujer de preferencia")]
        );
        assert_eq!(
            signs("We hire people regardless of age, gender or disability."),
            []
        );
    }

    #[test]
    fn an_ordinary_posting_has_no_sign_of_a_scam() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/jobs");
        let mut read = 0;
        for file in fs::read_dir(folder).expect("the jobs") {
            let path = file.expect("a file").path();
            let posting = fs::read_to_string(&path).expect("a posting");
            let found = warnings(&posting);
            assert!(
                found.iter().all(|warning| !warning.sign.is_of_scams()),
                "{path:?}: {found:?}"
            );
            read += 1;
        }
        assert!(read > 0);
    }

    #[test]
    fn mexico_needs_a_name_that_is_only_there() {
        for posting in [
            "Cajera\nZapopan, Jalisco",
            "Sueldo $9,000, IMSS e INFONAVIT",
            "Analyst\nLocation: Mexico City",
        ] {
            assert_eq!(region_of(posting), Some(Region::Mexico), "{posting}");
        }
        for posting in [
            "Cook in a Mexican restaurant in Santa Fe, New Mexico",
            "Cajera en León. Sueldo $9,000, prestaciones de ley",
            "Sales for our customers in Mexico, from Austin, Texas",
            "Guadalajara",
        ] {
            assert_eq!(region_of(posting), None, "{posting}");
        }
    }

    #[test]
    fn a_hostile_posting_takes_little_time() {
        let parts = ["must be a a a a a a the the the ", "no no no se se de de "];
        for part in parts {
            let posting = part.repeat(100_000 / part.len());
            let start = Instant::now();
            let _ = warnings(&posting);
            let taken = start.elapsed();
            assert!(taken < Duration::from_secs(20), "{part}: {taken:?}");
        }
    }
}
