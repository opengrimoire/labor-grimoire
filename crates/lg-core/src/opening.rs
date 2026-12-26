//! The open jobs of the companies that the person follows.

use std::collections::BTreeSet;

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// An open job, as its company lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// How the site names the job in an address.
    pub id: String,
    /// Name of the job.
    pub title: String,
    /// Where it is, in the words of the company, or an empty text.
    pub place: String,
    /// The codes of the countries that it names.
    pub countries: BTreeSet<String>,
    /// Whether the company says that it is remote.
    pub is_remote: bool,
    /// Day of the posting.
    pub posted: Option<Date>,
    /// Last day to apply.
    pub closes: Option<Date>,
    /// The page of the job.
    pub address: String,
}

/// Why the last check of a company did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// The app could not reach the site.
    Unreachable,
    /// The site asked the app to wait, or it has a problem.
    Busy,
    /// The site has no list of this company any more.
    Gone,
    /// The site refused, or its answer has another shape.
    Unreadable,
}

/// A company that the person follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    /// The board of the company, as `lever/main/nube`.
    pub board: String,
    /// Name of the company.
    pub name: String,
    /// When the person started to follow it.
    pub followed: Timestamp,
    /// When the app last asked its site, also without an answer.
    pub tried: Option<Timestamp>,
    /// When its list of jobs was last read.
    pub checked: Option<Timestamp>,
    /// What went wrong when the app last asked.
    pub trouble: Option<Trouble>,
    /// How many jobs of the last list could not be read.
    pub unreadable: usize,
    /// The mark that the site gave to its last list.
    pub mark: Option<String>,
    /// The version of the reader that read the last list. Another one has to read it again.
    pub reader: u32,
    /// When the person last saw its jobs. The later ones are new.
    pub seen: Option<Timestamp>,
}
