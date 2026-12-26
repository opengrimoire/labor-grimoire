//! The companies with a known board. The list is in the app, so a search asks nothing from the internet.
//!
//! It comes from the registry of career-ops (CC BY 4.0), and `scripts/build-companies.ts` makes it.

use std::cmp::Reverse;
use std::sync::LazyLock;

use lg_core::text::comparable;

use crate::systems::{Board, Place, System};

const LIST: &str = include_str!("../data/companies.tsv");

/// A company of the list.
#[derive(Clone, Copy, Debug)]
struct Company {
    system: System,
    place: Place,
    board: &'static str,
    name: &'static str,
}

/// A company that a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Name of the company.
    pub name: &'static str,
    /// Its board.
    pub board: Board,
}

impl Company {
    fn found(self) -> Option<Found> {
        Some(Found {
            name: self.name,
            board: Board::new(self.system, self.place, self.board).ok()?,
        })
    }
}

/// The companies, each one with the letters to compare.
static COMPANIES: LazyLock<Vec<(String, Company)>> = LazyLock::new(|| {
    let mut part = None;
    let mut companies = Vec::new();
    for line in LIST.lines() {
        if let Some(title) = line.strip_prefix("# ") {
            part = title
                .split_once(' ')
                .and_then(|(system, place)| Some((System::named(system)?, Place::named(place)?)));
        } else if let (Some((system, place)), Some((board, name))) = (part, line.split_once('\t')) {
            companies.push((
                comparable(name),
                Company {
                    system,
                    place,
                    board,
                    name,
                },
            ));
        }
    }
    companies
});

/// All the companies of the list.
pub fn all() -> impl Iterator<Item = Found> {
    COMPANIES.iter().filter_map(|(_, company)| company.found())
}

/// The companies whose name has all the words of a text, the best ones first. A word can be only its start.
#[must_use]
pub fn search(text: &str, most: usize) -> Vec<Found> {
    let text = comparable(text);
    let words: Vec<&str> = text.split(' ').filter(|word| !word.is_empty()).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let starts = |name: &str, word: &str| {
        name.match_indices(word).any(|(place, _)| {
            !name[..place]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
        })
    };
    let mut found: Vec<&(String, Company)> = COMPANIES
        .iter()
        .filter(|(name, _)| words.iter().all(|word| starts(name, word)))
        .collect();
    found.sort_by_key(|(name, _)| {
        (
            Reverse(*name == text),
            Reverse(name.starts_with(&text)),
            name.len(),
            name,
        )
    });
    found
        .into_iter()
        .filter_map(|(_, company)| company.found())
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
    fn a_company_is_found_by_the_start_of_its_words() {
        let found = search("square en", 5);
        assert!(
            found.iter().any(|one| one.name == "Square Enix"),
            "{found:?}"
        );
        assert!(
            search("quare", 5)
                .iter()
                .all(|one| !one.name.starts_with("Square"))
        );
        assert!(search("  ", 5).is_empty());
        assert_eq!(search("a", 5).len(), 5);
    }

    #[test]
    fn a_board_gives_the_name_of_its_company() {
        let found = search("square enix", 1).remove(0);
        assert_eq!(name_of(&found.board), Some("Square Enix"));
        let other =
            Board::new(System::Lever, Place::Main, "no-company-has-this-one").expect("a good name");
        assert_eq!(name_of(&other), None);
    }
}
