//! The form systems that give the open jobs of a company to programs.
//!
//! Each system has its own answers. All of them become one [`Raw`] job, and the rest of the app never sees a difference.

mod answers;
mod board;
pub mod himalayas;
mod personio;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use jiff::civil::Date;

use lg_core::country;
use lg_core::language::Language;
use lg_core::opening::Opening;

pub use board::{Board, Link, Place, System, hosts, link};

use crate::Posting;
use crate::net::Address;
use crate::words::{contract, is_remote, join, names_remote, remote, salary, short};

/// The answer of a system about all the open jobs of a company.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// The jobs that could be read, each one once.
    pub openings: Vec<Opening>,
    /// How many jobs could not be read.
    pub unreadable: usize,
    /// Where the next part of the list starts, when this is not the end.
    pub next: Option<usize>,
}

impl Listing {
    /// Whether a job that is not here is really not in the list.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.unreadable == 0 && self.next.is_none()
    }
}

/// The answer does not have the shape of its system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the answer of the site has another shape")]
pub struct Unreadable;

/// Amounts, currency and unit of time of a salary.
#[derive(Debug, Default)]
struct Pay {
    amounts: [Option<f64>; 2],
    currency: String,
    unit: String,
}

/// A job as its system gives it.
#[derive(Debug, Default)]
struct Raw {
    id: String,
    title: String,
    company: String,
    places: Vec<String>,
    /// Codes of countries.
    countries: Vec<String>,
    /// Nothing when the system does not say it.
    is_remote: Option<bool>,
    /// Codes or words of the contract.
    contract: Vec<String>,
    /// The salary in the words of the company.
    salary: String,
    /// The salary in numbers, for a system without words.
    pay: Pay,
    posted: Option<Date>,
    closes: Option<Date>,
    address: String,
    /// The parts of the text: a title, which can be empty, and HTML.
    parts: Vec<(String, String)>,
}

/// What a system answers: its jobs, how many could not be read, and where the next part starts.
#[derive(Debug, Default)]
struct Answer {
    jobs: Vec<Raw>,
    unreadable: usize,
    next: Option<usize>,
}

impl Raw {
    /// The codes that the system gives, or the countries that the places name when it gives none.
    fn countries(&self) -> BTreeSet<&'static str> {
        let known: BTreeSet<_> = self
            .countries
            .iter()
            .filter_map(|code| country::code(&code.trim().to_ascii_uppercase()))
            .collect();
        if known.is_empty() {
            self.places
                .iter()
                .flat_map(|place| country::of_place(place))
                .collect()
        } else {
            known
        }
    }

    /// Whether the system or a place of the job says that it is remote.
    fn is_remote(&self) -> bool {
        self.is_remote == Some(true) || self.places.iter().any(|place| is_remote(place))
    }

    /// Whether the job is remote for a search. A title such as "Cook (Remote)" counts when the system says nothing.
    fn seems_remote(&self) -> bool {
        self.is_remote() || (self.is_remote.is_none() && names_remote(&self.title))
    }

    fn opening(self, board: &Board) -> Option<Opening> {
        let title = short(&self.title);
        let own = board.page(&self.id).ok()?;
        (!title.is_empty()).then(|| Opening {
            title,
            place: join(self.places.iter().cloned(), "; "),
            countries: self.countries().into_iter().map(str::to_owned).collect(),
            is_remote: self.seems_remote(),
            posted: self.posted,
            closes: self.closes,
            address: Address::read(&self.address)
                .unwrap_or(own)
                .as_str()
                .to_owned(),
            id: self.id,
        })
    }

    fn text(&self) -> String {
        let mut parts = Vec::new();
        for (title, html) in &self.parts {
            let text = crate::html::text(html);
            if !text.is_empty() {
                parts.extend(Some(crate::html::text(title)).filter(|title| !title.is_empty()));
                parts.push(text);
            }
        }
        parts.join("\n\n")
    }

    fn posting(&self) -> Posting {
        let text = self.text();
        let language = Language::of([text.clone()]);
        // A place such as "León" gets its country, which the system says apart.
        let named: BTreeSet<&str> = self
            .places
            .iter()
            .flat_map(|place| country::of_place(place))
            .collect();
        let missing = self
            .countries()
            .into_iter()
            .filter(|code| !named.contains(code))
            .filter_map(|code| country::name(code, language))
            .map(str::to_owned);
        let mut places: Vec<String> = match &self.places[..] {
            [only] => vec![join([only.clone()].into_iter().chain(missing), ", ")],
            several => several.iter().cloned().chain(missing).collect(),
        };
        if self.is_remote() && !places.iter().any(|place| is_remote(place)) {
            places.insert(0, remote(language).to_owned());
        }
        let codes: Vec<&str> = self.contract.iter().map(String::as_str).collect();
        let words = short(&self.salary);
        let Pay {
            amounts,
            currency,
            unit,
        } = &self.pay;
        Posting {
            title: short(&self.title),
            company: short(&self.company),
            place: join(places, "; "),
            salary: if words.is_empty() {
                salary(*amounts, currency, unit, language)
            } else {
                words
            },
            contract: contract(&codes, language),
            posted: self.posted,
            text,
        }
    }
}

impl Board {
    fn answer(&self, bytes: &[u8]) -> Result<Answer, Unreadable> {
        match self.system() {
            System::Personio => personio::read(bytes),
            system => answers::read(system, bytes),
        }
    }

    /// Reads the answer of [`Board::list`].
    ///
    /// # Errors
    ///
    /// Fails when the answer is not a list of this system. One job that cannot be read is only counted.
    pub fn read_list(&self, bytes: &[u8]) -> Result<Listing, Unreadable> {
        let answer = self.answer(bytes)?;
        let mut listing = Listing {
            unreadable: answer.unreadable,
            next: answer.next,
            ..Listing::default()
        };
        let mut found = BTreeSet::new();
        for raw in answer.jobs {
            match raw.opening(self) {
                Some(opening) if found.insert(opening.id.clone()) => listing.openings.push(opening),
                Some(_) => {}
                None => listing.unreadable += 1,
            }
        }
        Ok(listing)
    }

    /// Reads one job in the answer of [`Board::job`]. Nothing when the job is not there, because it is closed.
    ///
    /// # Errors
    ///
    /// Fails when the answer is not of this system, or when a job that could be this one cannot be read.
    pub fn read_job(&self, job: &str, bytes: &[u8]) -> Result<Option<Posting>, Unreadable> {
        let answer = self.answer(bytes)?;
        let found = answer
            .jobs
            .iter()
            .find(|raw| raw.id.eq_ignore_ascii_case(job));
        match found {
            Some(raw) => Ok(Some(raw.posting())),
            None if answer.unreadable > 0 => Err(Unreadable),
            None => Ok(None),
        }
    }
}
