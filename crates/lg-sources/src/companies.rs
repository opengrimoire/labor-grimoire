//! The companies with a known board. The list is in the app, so a search asks nothing from the internet.
//!
//! It comes from the registry of career-ops (CC BY 4.0), and `scripts/build-companies.ts` makes it.
//! A second list has the countries where a company had open jobs on one day. `scripts/build-countries.ts` makes it from
//! one slow pass over the sites. Many companies are not in it, so a missing country says nothing.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::LazyLock;

use lg_core::text::{comparable, has_words};

use crate::systems::{Board, Place, System};

const LIST: &str = include_str!("../data/companies.tsv");
const COUNTRIES: &str = include_str!("../data/countries.tsv");

/// A company of the list.
#[derive(Clone, Copy, Debug)]
struct Company {
    system: System,
    place: Place,
    board: &'static str,
    name: &'static str,
    /// Codes with a space between them.
    countries: &'static str,
}

/// A company that a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Name of the company.
    pub name: &'static str,
    /// Its board.
    pub board: Board,
    /// It had open jobs in the country of the search, on [`seen`].
    pub is_local: bool,
}

impl Company {
    fn found(self, country: Option<&str>) -> Option<Found> {
        Some(Found {
            name: self.name,
            board: Board::new(self.system, self.place, self.board).ok()?,
            is_local: self.is_in(country),
        })
    }

    fn is_in(self, country: Option<&str>) -> bool {
        country.is_some_and(|code| self.countries.split_whitespace().any(|one| one == code))
    }
}

/// The lines of a list, each one with the system and the place of the title above it.
fn lines(list: &'static str) -> impl Iterator<Item = (System, Place, &'static str, &'static str)> {
    let mut part = None;
    list.lines().filter_map(move |line| {
        if let Some(title) = line.strip_prefix("# ") {
            part = title
                .split_once(' ')
                .and_then(|(system, place)| Some((System::named(system)?, Place::named(place)?)));
            return None;
        }
        let ((system, place), (board, text)) = (part?, line.split_once('\t')?);
        Some((system, place, board, text))
    })
}

/// The companies, each one with the letters to compare.
static COMPANIES: LazyLock<Vec<(String, Company)>> = LazyLock::new(|| {
    let countries: HashMap<_, _> = lines(COUNTRIES)
        .map(|(system, place, board, codes)| ((system, place, board), codes))
        .collect();
    lines(LIST)
        .map(|(system, place, board, name)| {
            let key = (system, place, board);
            (
                comparable(name),
                Company {
                    system,
                    place,
                    board,
                    name,
                    countries: countries.get(&key).copied().unwrap_or_default(),
                },
            )
        })
        .collect()
});

/// All the companies of the list.
pub fn all() -> impl Iterator<Item = Found> {
    COMPANIES
        .iter()
        .filter_map(|(_, company)| company.found(None))
}

/// The day of the list of countries, such as `2026-12-26`.
#[must_use]
pub fn seen() -> &'static str {
    COUNTRIES
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("## "))
        .unwrap_or_default()
}

/// The companies that had open jobs in a country on the day of [`seen`], by their name.
#[must_use]
pub fn in_country(code: &str) -> Vec<Found> {
    let mut found: Vec<&(String, Company)> = COMPANIES
        .iter()
        .filter(|(_, company)| company.is_in(Some(code)))
        .collect();
    found.sort_by_key(|(name, _)| name);
    found
        .into_iter()
        .filter_map(|(_, company)| company.found(Some(code)))
        .collect()
}

/// The companies whose name has all the words of a text, the best ones first. A word can be only its start.
///
/// Of the names that fit as well, those with jobs in the country come first.
#[must_use]
pub fn search(text: &str, country: Option<&str>, most: usize) -> Vec<Found> {
    let text = comparable(text);
    if text.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<&(String, Company)> = COMPANIES
        .iter()
        .filter(|(name, _)| has_words(name, &text))
        .collect();
    found.sort_by_key(|(name, company)| {
        (
            Reverse(*name == text),
            Reverse(name.starts_with(&text)),
            Reverse(company.is_in(country)),
            name.len(),
            name,
        )
    });
    found
        .into_iter()
        .filter_map(|(_, company)| company.found(country))
        .take(most)
        .collect()
}

/// The name of the company of a board, when the list has it.
#[must_use]
pub fn name_of(board: &Board) -> Option<&'static str> {
    COMPANIES
        .iter()
        .map(|(_, company)| company)
        .find(|company| {
            company.system == board.system()
                && company.board.eq_ignore_ascii_case(board.name())
                && company.place == board.place()
        })
        .map(|company| company.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_company_has_a_good_board() {
        let lines = LIST.lines().filter(|line| !line.starts_with("# ")).count();
        assert!(lines > 20_000);
        assert_eq!(COMPANIES.len(), lines);
        for (_, company) in COMPANIES.iter() {
            let board = Board::new(company.system, company.place, company.board);
            assert!(
                board.is_ok_and(|board| board.list(0).is_ok()),
                "{company:?}"
            );
        }
    }

    #[test]
    fn every_line_of_the_countries_has_its_company_and_good_codes() {
        assert!(seen().parse::<jiff::civil::Date>().is_ok());
        let count = COUNTRIES
            .lines()
            .filter(|line| !line.starts_with('#'))
            .count();
        let companies = COMPANIES
            .iter()
            .filter(|(_, one)| !one.countries.is_empty());
        assert_eq!(companies.count(), count);
        for (system, place, board, codes) in lines(COUNTRIES) {
            let is_good = codes.split(' ').all(lg_core::country::is_code);
            assert!(is_good, "{system:?} {place:?} {board}: {codes}");
        }
    }

    #[test]
    fn companies_with_jobs_in_the_country_come_first() {
        let here = in_country("MX");
        assert!(here.len() > 100 && here.iter().all(|one| one.is_local));
        assert!(here.iter().any(|one| one.name.contains("Bosch")));
        assert!(in_country("").is_empty() && in_country("ZZ").is_empty());
        let found = search("bo", Some("MX"), 20);
        assert!(
            found.is_sorted_by_key(|one| Reverse(one.is_local)),
            "{found:?}"
        );
        assert!(found[0].is_local);
        assert!(search("bo", None, 20).iter().all(|one| !one.is_local));
    }

    #[test]
    fn a_company_is_found_by_the_start_of_its_words() {
        let found = search("square en", None, 5);
        assert!(
            found.iter().any(|one| one.name == "Square Enix"),
            "{found:?}"
        );
        assert!(
            search("quare", None, 5)
                .iter()
                .all(|one| !one.name.starts_with("Square"))
        );
        assert!(search("  ", None, 5).is_empty());
        assert_eq!(search("a", None, 5).len(), 5);
    }

    #[test]
    fn a_board_gives_the_name_of_its_company() {
        let found = search("square enix", None, 1).remove(0);
        assert_eq!(name_of(&found.board), Some("Square Enix"));
        let other =
            Board::new(System::Lever, Place::Main, "no-company-has-this-one").expect("a good name");
        assert_eq!(name_of(&other), None);
    }
}
