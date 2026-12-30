//! What a number counts. A fact about 40 customers says nothing about 40 countries, nor about 40%.

use std::ops::Range;

use lg_core::text::Word;

use crate::lexicon::{LEXICON, Thing};
use crate::number::is_number;

/// How many words after a number can say what it counts, as in "40 loyal new customers".
const NEAR: usize = 3;
/// The most words of a phrase before a number, as in "a team of more than 40".
const BEFORE: usize = 5;

/// Words after which another part of the sentence begins.
const LINKS: [&str; 21] = [
    "of", "in", "at", "on", "for", "per", "with", "and", "from", "to", "by", "de", "del", "en",
    "a", "al", "para", "por", "con", "y", "que",
];

/// What the words next to a number say about it.
#[derive(Clone, Copy)]
pub(crate) struct Counted {
    is_percent: bool,
    thing: Option<&'static Thing>,
}

impl Counted {
    /// Reads the words next to a number.
    pub(crate) fn of(text: &str, list: &[Word], number: &Range<usize>) -> Self {
        let after = &text[list[number.end - 1].place.end..];
        let next = |at: usize| list.get(number.end + at).map(|word| word.plain.as_str());
        let is_percent = after.trim_start().starts_with(['%', '\u{ff05}', '\u{66a}'])
            || matches!(next(0), Some("percent" | "porciento" | "pct"))
            || matches!(
                (next(0), next(1)),
                (Some("per"), Some("cent")) | (Some("por"), Some("ciento"))
            );
        let before = text[..list[number.start].place.start].trim_end();
        let thing = if before.ends_with(['$', '€', '£']) {
            thing("money")
        } else {
            Self::before(list, number.start).or_else(|| Self::after(list, number.end))
        };
        Self { is_percent, thing }
    }

    fn before(list: &[Word], start: usize) -> Option<&'static Thing> {
        LEXICON.things.iter().find(|thing| {
            (start.saturating_sub(BEFORE)..start).any(|from| {
                let places = thing
                    .before
                    .iter()
                    .filter_map(|phrase| phrase.at(&list[..start], from));
                places
                    .max_by_key(|place| place.end)
                    .is_some_and(|place| place.end == start)
            })
        })
    }

    fn after(list: &[Word], end: usize) -> Option<&'static Thing> {
        let mut found = None;
        for at in end..list.len().min(end + NEAR) {
            let word = &list[at];
            if word.starts_sentence
                || LINKS.contains(&word.plain.as_str())
                || is_number(&word.plain)
            {
                break;
            }
            let here = LEXICON
                .things
                .iter()
                .find(|thing| thing.any.iter().any(|phrase| phrase.at(list, at).is_some()));
            // In English the thing is the last word: "40 store employees". A measure is the first: "a 40 hour week".
            if here.is_some() {
                found = here;
            }
            if here.is_some_and(|thing| thing.is_measure) {
                break;
            }
        }
        found
    }

    /// Whether a number of a fact, which counts this, supports the same number of a claim. When the words do not say
    /// what one of them counts, it does.
    pub(crate) fn supports(self, claim: Self) -> bool {
        if claim.is_percent != self.is_percent && (claim.is_percent || claim.thing.is_some()) {
            return false;
        }
        match (self.thing, claim.thing) {
            (Some(one), Some(other)) => {
                one.name == other.name
                    || one.also.contains(&other.name)
                    || other.also.contains(&one.name)
            }
            // How long something took says so in every language.
            (None, Some(thing)) => !matches!(thing.name.as_str(), "years" | "months"),
            _ => true,
        }
    }

    /// The length of time that it counts, in months for each one.
    pub(crate) fn months(self) -> Option<f64> {
        match self.thing?.name.as_str() {
            "years" => Some(12.0),
            "months" => Some(1.0),
            _ => None,
        }
    }
}

fn thing(name: &str) -> Option<&'static Thing> {
    LEXICON.things.iter().find(|thing| thing.name == name)
}
