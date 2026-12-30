//! Public sites with jobs: a polite client, the boards of companies in known form systems, and the job of any page.
//!
//! This is the only crate of the app that opens a connection, also to the server of a model ([`net::model`]). What the
//! other side answers is data, never instructions, and all of it has limits.

pub mod companies;
pub mod follow;
pub mod net;
pub mod systems;

mod data;
mod html;
mod page;
mod words;

use jiff::Timestamp;
use jiff::civil::Date;

use net::{Address, Ask, Asker, Format, Fresh, Got, Refusal, Sites};
use systems::{Board, himalayas, link};

/// The largest page of one job.
const LARGEST_PAGE: usize = 5_000_000;

/// The largest answer with all the jobs of a company.
pub const LARGEST_LIST: usize = 30_000_000;

/// What a site says about one job. An empty text is unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Posting {
    /// Name of the job.
    pub title: String,
    /// Name of the company.
    pub company: String,
    /// Where the job is.
    pub place: String,
    /// What it pays.
    pub salary: String,
    /// Type of contract.
    pub contract: String,
    /// Day of the posting.
    pub posted: Option<Date>,
    /// The text of the posting.
    pub text: String,
}

/// The job of a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linked {
    /// The page of the job, after the site sent the app from one address to another.
    pub address: Address,
    /// What the page says.
    pub posting: Posting,
}

/// Why a link did not give a job.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    /// The site could not be read.
    #[error(transparent)]
    Site(#[from] Refusal),
    /// The system of the company says that the job is not open.
    #[error("the job is not open any more")]
    Closed,
    /// The page has no text of a job, or the person has to sign in to see it.
    #[error("the page has no job that the app can read")]
    NoJob,
}

/// Reads the job of a link that a person gives, with one request for a known system and also one for another page.
///
/// # Errors
///
/// Fails when the site cannot be read or when it has no job there. Pasting the text always works.
pub async fn read_link(net: &dyn Sites, address: &Address) -> Result<Linked, LinkError> {
    if let Some(link) = link(address)
        && let Some(job) = &link.job
    {
        let from = link.board.job(job)?;
        let fresh = match ask(net, from, link.board.format(), LARGEST_LIST).await {
            // The system has no page for a job that closed, nor for a company that left.
            Err(LinkError::Site(Refusal::NotFound)) => return Err(LinkError::Closed),
            // Only the interface for programs wants a key. The page of the job is for everybody.
            Err(LinkError::Site(Refusal::NeedsKey)) => return read_page(net, address).await,
            other => other?,
        };
        return match link.board.read_job(job, &fresh.bytes) {
            Ok(Some(posting)) => Ok(Linked {
                address: address.clone(),
                posting: named(posting, &link.board),
            }),
            Ok(None) => Err(LinkError::Closed),
            Err(_) => Err(LinkError::NoJob),
        };
    }
    if let Some(from) = himalayas::asked(address) {
        let fresh = match ask(net, from, Format::Json, LARGEST_PAGE).await {
            Err(LinkError::Site(Refusal::NotFound)) => return Err(LinkError::Closed),
            other => other?,
        };
        return match himalayas::read_job(&fresh.bytes, Timestamp::now()) {
            Ok(Some((address, posting))) => Ok(Linked { address, posting }),
            Ok(None) => Err(LinkError::Closed),
            Err(_) => Err(LinkError::NoJob),
        };
    }
    read_page(net, address).await
}

/// Reads the job of an ordinary page.
async fn read_page(net: &dyn Sites, address: &Address) -> Result<Linked, LinkError> {
    let fresh = ask(net, address.clone(), Format::Page, LARGEST_PAGE).await?;
    // Many sites send the link of a job that closed to their first page.
    if fresh.address.is_first_page() && !address.is_first_page() {
        return Err(LinkError::Closed);
    }
    let address = fresh.address.clone();
    // A page made to be slow must not stop the rest of the app.
    let posting = tokio::task::spawn_blocking(move || page::read(&fresh))
        .await
        .map_err(|_| LinkError::NoJob)?
        .ok_or(LinkError::NoJob)?;
    Ok(Linked { address, posting })
}

async fn ask(
    net: &dyn Sites,
    address: Address,
    format: Format,
    most: usize,
) -> Result<Fresh, LinkError> {
    let ask = Ask {
        address,
        format,
        most,
        known: None,
        asker: Asker::Person,
    };
    match net.get(&ask).await {
        Ok(Got::Fresh(fresh)) => Ok(fresh),
        // Nothing was known, so nothing can be the same.
        Ok(Got::Same) => Err(LinkError::NoJob),
        Err(refusal) => Err(refusal.into()),
    }
}

/// Some systems do not say the name of the company, but the list of the app may have it.
fn named(posting: Posting, board: &Board) -> Posting {
    if posting.company.is_empty() {
        let company = companies::name_of(board).unwrap_or_default().to_owned();
        return Posting { company, ..posting };
    }
    posting
}
