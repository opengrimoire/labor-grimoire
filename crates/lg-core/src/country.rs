//! Names of the countries. Answers to forms need them in every language of the documents.
//!
//! `countries.json` has the names of the Unicode CLDR 48, and a few more that people write. The license of the data is in
//! `LICENSE-UNICODE`, and `docs/credits.md` has the credit.

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use serde::Deserialize;

use crate::language::Language;
use crate::text::{Word, words};

/// Words that make another place of the name of a country, such as "New Mexico".
const OTHER_PLACE: [&str; 3] = ["new", "nuevo", "nueva"];
/// The code of the country that shares its name with a state of the United States.
const GEORGIA: &str = "GE";
/// Countries with a name that is also a city or a region somewhere else, such as Granada in Spain.
const ALSO_A_CITY: [&str; 16] = [
    "BL", "DM", "GD", "GG", "GP", "JE", "JM", "JO", "LB", "LC", "MF", "MS", "RE", "SH", "SM", "WS",
];
/// A name with no more letters than this counts only in capital letters, because "us" is also a word.
const LONGEST_SHORT_NAME: usize = 3;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Country {
    code: String,
    es: String,
    en: String,
    /// Other names in any language.
    #[serde(default)]
    also: Vec<String>,
}

impl Country {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.es.as_str(), self.en.as_str()]
            .into_iter()
            .chain(self.also.iter().map(String::as_str))
    }
}

/// A name to look for in a text.
struct Name {
    words: Vec<String>,
    code: &'static str,
    is_short: bool,
}

static COUNTRIES: LazyLock<Vec<Country>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("countries.json")).expect("a test reads the same table")
});

/// The names by their first word, the longest ones first.
static NAMES: LazyLock<HashMap<String, Vec<Name>>> = LazyLock::new(|| {
    let mut names: HashMap<String, Vec<Name>> = HashMap::new();
    for country in COUNTRIES.iter().filter(|country| country.code != GEORGIA) {
        for name in country.names() {
            let words: Vec<String> = words(name).into_iter().map(|word| word.plain).collect();
            let Some(first) = words.first().cloned() else {
                continue;
            };
            names.entry(first).or_default().push(Name {
                words,
                code: &country.code,
                is_short: name.len() <= LONGEST_SHORT_NAME,
            });
        }
    }
    for same in names.values_mut() {
        same.sort_by_key(|name| std::cmp::Reverse(name.words.len()));
    }
    names
});

/// A whole name without case, accents and the small words that each table writes in its way, such as "&" and "St.".
fn plain(text: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    for word in words(text) {
        match word.plain.as_str() {
            "and" | "y" | "the" => {}
            "saint" => kept.push("st".to_owned()),
            _ => kept.push(word.plain),
        }
    }
    kept.join(" ")
}

/// The code of each whole name.
static WHOLE_NAMES: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    COUNTRIES
        .iter()
        .flat_map(|country| country.names().map(|name| (plain(name), &*country.code)))
        .collect()
});

fn country(code: &str) -> Option<&'static Country> {
    COUNTRIES.iter().find(|country| country.code == code)
}

/// The code of a country as the app keeps it, when the text is one.
#[must_use]
pub fn code(text: &str) -> Option<&'static str> {
    country(text).map(|country| country.code.as_str())
}

/// Whether the text is the code of a country, as two capital letters of ISO 3166.
#[must_use]
pub fn is_code(text: &str) -> bool {
    country(text).is_some()
}

/// The name of a country in one language.
#[must_use]
pub fn name(code: &str, language: Language) -> Option<&'static str> {
    country(code).map(|country| match language {
        Language::Es => country.es.as_str(),
        Language::En => country.en.as_str(),
    })
}

/// Every name of a country, in all languages.
pub fn names(code: &str) -> impl Iterator<Item = &'static str> {
    country(code).into_iter().flat_map(Country::names)
}

/// The codes of the countries that a text names. "Georgia" is not one of them, because it is also a state of the United
/// States.
#[must_use]
pub fn named_in(text: &str) -> BTreeSet<&'static str> {
    let words = words(text);
    let mut found = BTreeSet::new();
    let mut at = 0;
    while at < words.len() {
        let is_other = at > 0 && OTHER_PLACE.contains(&words[at - 1].plain.as_str());
        let name = NAMES
            .get(&words[at].plain)
            .into_iter()
            .flatten()
            .find(|name| !is_other && name.is_at(text, &words[at..]));
        if let Some(name) = name {
            found.insert(name.code);
        }
        at += name.map_or(1, |name| name.words.len());
    }
    found
}

/// The countries of a place as a job writes it, such as "Granada, España". A name that is also a city or a region
/// counts only at the end of a longer place, such as "Beirut, Lebanon".
#[must_use]
pub fn of_place(text: &str) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for place in text.split(';') {
        let mut parts = place
            .split([',', '/', '|', '(', ')', '\u{2013}', '\u{2014}'])
            .flat_map(|part| part.split(" - "))
            .filter(|part| !words(part).is_empty());
        let has_start = parts.next().is_some();
        let last = parts.last().filter(|_| has_start).and_then(of_name);
        found.extend(
            named_in(place)
                .into_iter()
                .filter(|code| !ALSO_A_CITY.contains(code) || last == Some(*code)),
        );
    }
    found
}

/// The code of a country from a text that is only its name, such as a field of a site. Here "Georgia" is a country.
#[must_use]
pub fn of_name(text: &str) -> Option<&'static str> {
    WHOLE_NAMES.get(&plain(text)).copied()
}

impl Name {
    fn is_at(&self, text: &str, rest: &[Word]) -> bool {
        rest.len() >= self.words.len()
            && self
                .words
                .iter()
                .zip(rest)
                .all(|(name, word)| *name == word.plain)
            && (!self.is_short || !text[rest[0].place.clone()].contains(char::is_lowercase))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(text: &str) -> Vec<&'static str> {
        named_in(text).into_iter().collect()
    }

    #[test]
    fn a_text_that_is_only_a_name_gives_its_country() {
        assert_eq!(of_name("México"), Some("MX"));
        assert_eq!(of_name("united kingdom"), Some("GB"));
        assert_eq!(of_name("Georgia"), Some("GE"));
        assert_eq!(of_name("Antigua and Barbuda"), Some("AG"));
        assert_eq!(of_name("Saint Lucia"), Some("LC"));
        assert_eq!(of_name("Austin, United States"), None);
        assert_eq!(of_name(""), None);
    }

    #[test]
    fn every_country_has_one_code_and_two_names() {
        let codes: BTreeSet<&str> = COUNTRIES.iter().map(|one| one.code.as_str()).collect();
        assert_eq!(codes.len(), COUNTRIES.len());
        assert!(
            COUNTRIES
                .iter()
                .all(|one| one.names().all(|name| !name.is_empty()))
        );
        assert_eq!(name("MX", Language::Es), Some("México"));
        assert_eq!(name("MX", Language::En), Some("Mexico"));
        assert_eq!(name("mx", Language::En), None);
    }

    #[test]
    fn a_question_names_its_countries() {
        assert_eq!(codes("¿Tienes permiso para trabajar en Mexico?"), ["MX"]);
        for text in [
            "Are you authorized to work in the United States?",
            "Can you work in the U.S.?",
            "Work permit (USA)",
            "Permiso para trabajar en Estados Unidos",
        ] {
            assert_eq!(codes(text), ["US"], "{text}");
        }
        assert_eq!(
            codes("Authorized to work in the US or Canada?"),
            ["CA", "US"]
        );
    }

    #[test]
    fn a_city_with_the_name_of_a_country_is_not_the_country() {
        let codes = |text| of_place(text).into_iter().collect::<Vec<_>>();
        for text in [
            "Guadalupe, Nuevo León",
            "Jersey City, NJ",
            "Lebanon, NH",
            "Granada",
            "Jamaica, NY",
            "Santa Lucía",
            "Atlanta, Georgia",
            "",
        ] {
            assert_eq!(codes(text), [""; 0], "{text}");
        }
        assert_eq!(codes("Granada, España"), ["ES"]);
        assert_eq!(codes("Beirut, Lebanon"), ["LB"]);
        assert_eq!(codes("Remote (Jamaica)"), ["JM"]);
        assert_eq!(codes("Ciudad de México"), ["MX"]);
        assert_eq!(codes("Remote - Mexico"), ["MX"]);
        assert_eq!(codes("USA; Kingston, Jamaica"), ["JM", "US"]);
        assert_eq!(codes("Mexico, Colombia"), ["CO", "MX"]);
    }

    #[test]
    fn a_word_that_is_not_a_country_does_not_count() {
        for text in [
            "Why do you want to work with us?",
            "Do you live in New Mexico or New Jersey?",
            "Can you work from Atlanta, Georgia?",
        ] {
            assert_eq!(codes(text), [""; 0], "{text}");
        }
    }
}
