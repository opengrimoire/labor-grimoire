//! The whole list of open jobs of a company.

use lg_core::opening::Opening;

use crate::LARGEST_LIST;
use crate::net::{Ask, Asker, Got, Refusal, Sites};
use crate::systems::Board;

/// The version of the readers of the systems. A change in what they read raises it, and then every list is read again.
pub const READER: u32 = 2;

/// The most parts of one list. A list of a system with parts has 100 jobs in each one.
const MOST_PARTS: usize = 30;

/// Why a list could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    /// The site did not give it.
    #[error(transparent)]
    Site(#[from] Refusal),
    /// The answer has another shape.
    #[error("the answer of the site has another shape")]
    Unreadable,
}

/// The open jobs of a company.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    /// The jobs that could be read.
    pub openings: Vec<Opening>,
    /// How many jobs could not be read.
    pub unreadable: usize,
    /// Whether a job that is not here is really not open.
    pub is_complete: bool,
    /// The mark of the list, to ask only for a changed one.
    pub mark: Option<String>,
}

/// Reads the list of a company. Nothing when it is the same as the one with the mark.
///
/// # Errors
///
/// Fails when the site does not give a list that can be read.
pub async fn read_list(
    net: &dyn Sites,
    board: &Board,
    known: Option<&str>,
    asker: Asker,
) -> Result<Option<List>, ListError> {
    let mut list = List::default();
    let mut start = 0;
    for part in 0..MOST_PARTS {
        let ask = Ask {
            address: board.list(start)?,
            format: board.format(),
            most: LARGEST_LIST,
            known: known.filter(|_| part == 0).map(str::to_owned),
            asker,
        };
        let fresh = match net.get(&ask).await? {
            Got::Same => return Ok(None),
            Got::Fresh(fresh) => fresh,
        };
        let listing = board
            .read_list(&fresh.bytes)
            .map_err(|_| ListError::Unreadable)?;
        let is_complete = listing.is_complete();
        list.unreadable += listing.unreadable;
        for opening in listing.openings {
            // A list that changes between two parts can give a job again.
            if part == 0 || list.openings.iter().all(|one| one.id != opening.id) {
                list.openings.push(opening);
            }
        }
        match listing.next {
            Some(next) => start = next,
            None => {
                list.is_complete = is_complete && list.unreadable == 0;
                // The mark is only of the first part, so it says nothing about the others.
                list.mark = fresh.mark.filter(|_| part == 0);
                return Ok(Some(list));
            }
        }
    }
    Ok(Some(list))
}
