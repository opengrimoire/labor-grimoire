//! The only place of the app that asks something of the network. This part asks the sites of jobs, and [`model`] asks the
//! server of a model that the person chose.
//!
//! It asks slowly, one request at a time for each service, without cookies and with a name that says nothing about the
//! person. It never asks an address of the computer or of its network, also when a site sends it there.

mod address;
mod clock;
pub mod model;
mod resolver;

use std::error::Error;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use reqwest::header::{self, HeaderMap};
use reqwest::{Client, Response, StatusCode, redirect};
use tokio::time::Instant;

pub use address::Address;
use clock::Clock;
use resolver::PublicOnly;

/// The name that sites see.
const CLIENT_NAME: &str = "jobs-client/1.0";

/// How long a connection may take to open.
const CONNECT: Duration = Duration::from_secs(10);

/// How long a request may take in total with every address that it goes to, without the time that it waits for its turn.
const TOTAL: Duration = Duration::from_secs(30);

/// How many times a site can send the app to another address.
const MOST_STEPS: usize = 5;

/// The longest mark of a version that is kept.
const LONGEST_MARK: usize = 256;

/// Who wants an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// Somebody waits for it, so it goes first.
    Person,
    /// A check that the app does by itself.
    App,
}

/// The type of answer that a request wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Data of an interface for programs.
    Json,
    /// Data in the older form.
    Xml,
    /// A page for people.
    Page,
}

impl Format {
    const fn accept(self) -> &'static str {
        match self {
            Self::Json => "application/json",
            Self::Xml => "application/xml, text/xml;q=0.9",
            Self::Page => "text/html, application/xhtml+xml;q=0.9",
        }
    }

    fn is_of(self, kind: &str) -> bool {
        match self {
            Self::Json => kind == "application/json" || kind.ends_with("+json"),
            Self::Xml => matches!(kind, "application/xml" | "text/xml") || kind.ends_with("+xml"),
            Self::Page => matches!(kind, "text/html" | "application/xhtml+xml"),
        }
    }
}

/// One request.
#[derive(Clone, Debug)]
pub struct Ask {
    /// What is asked.
    pub address: Address,
    /// The type of answer that is wanted.
    pub format: Format,
    /// The most bytes that are read, after they are unpacked.
    pub most: usize,
    /// The mark of the version that the app already has.
    pub known: Option<String>,
    /// Who waits.
    pub asker: Asker,
}

/// The answer to a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Got {
    /// The site has the version that the app knows.
    Same,
    /// The content.
    Fresh(Fresh),
}

/// The content of an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fresh {
    /// The address that answered at the end.
    pub address: Address,
    /// The bytes, unpacked.
    pub bytes: Vec<u8>,
    /// The name of the letters that the site says, in lower case.
    pub charset: Option<String>,
    /// The mark of this version.
    pub mark: Option<String>,
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// It is not an address of a page.
    #[error("this is not an address of the web")]
    BadAddress,
    /// It leads to this computer or its network.
    #[error("this address is not on the open web")]
    NotPublic,
    /// The site forbids programs.
    #[error("{site} forbids programs")]
    Closed {
        /// The name of the site.
        site: &'static str,
    },
    /// There is nothing at this address, or not any more.
    #[error("the site has nothing at this address")]
    NotFound,
    /// The site does not want to answer, or wants a person.
    #[error("the site does not answer programs")]
    Refused,
    /// This address wants a key or an account, which the app never has.
    #[error("this address wants a key or an account")]
    NeedsKey,
    /// The site has too much work or a fault. It is left alone for some time.
    #[error("the site cannot answer before {until}")]
    Busy {
        /// When the app may ask again.
        until: Timestamp,
    },
    /// The answer is too large.
    #[error("the answer is too large")]
    TooLarge,
    /// The answer took too long.
    #[error("the site is too slow")]
    TooSlow,
    /// The answer is of another type.
    #[error("the answer is of another type")]
    WrongType,
    /// The site cannot be reached, mostly because there is no network.
    #[error("the site cannot be reached")]
    Unreachable,
}

/// An answer that comes later.
pub type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The sites that the app can ask. A test gives invented ones.
pub trait Sites: Send + Sync {
    /// Asks a site once.
    fn get<'a>(&'a self, ask: &'a Ask) -> Later<'a, Result<Got, Refusal>>;
}

/// No site at all, for an app that must not use the network.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSites;

impl Sites for NoSites {
    fn get<'a>(&'a self, _ask: &'a Ask) -> Later<'a, Result<Got, Refusal>> {
        Box::pin(std::future::ready(Err(Refusal::Unreachable)))
    }
}

impl Sites for Net {
    fn get<'a>(&'a self, ask: &'a Ask) -> Later<'a, Result<Got, Refusal>> {
        Box::pin(Self::get(self, ask))
    }
}

/// Asks the open web. A copy shares the turns of the services.
#[derive(Clone)]
pub struct Net {
    client: Client,
    clock: Arc<Clock>,
    #[cfg(test)]
    server: Option<std::net::SocketAddr>,
}

impl Net {
    /// Prepares the way to the web. It asks nothing yet.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no way to open safe connections.
    pub fn new() -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: client(PublicOnly::system())?,
            clock: Arc::default(),
            #[cfg(test)]
            server: None,
        })
    }

    /// Asks for one address and follows where its site sends it.
    ///
    /// # Errors
    ///
    /// Fails when a rule of the app or of the site forbids it, or when no good answer comes.
    pub async fn get(&self, ask: &Ask) -> Result<Got, Refusal> {
        let mut left = TOTAL;
        let mut address = ask.address.clone();
        for _ in 0..=MOST_STEPS {
            let turn = self
                .clock
                .turn(&address.service(), ask.asker)
                .await
                .map_err(|wait| Refusal::Busy { until: after(wait) })?;
            let start = Instant::now();
            let step = tokio::time::timeout(left, self.step(&address, ask))
                .await
                .unwrap_or(Err(Problem::Known(Refusal::TooSlow)));
            left = left.saturating_sub(start.elapsed());
            match step {
                Ok(Step::End(got)) => {
                    turn.went_well();
                    return Ok(got);
                }
                Ok(Step::Goes(target)) => {
                    turn.went_well();
                    drop(turn);
                    address = address.follow(&target)?;
                }
                Err(Problem::Known(refusal)) => return Err(refusal),
                Err(Problem::Overload(asked)) => {
                    return Err(Refusal::Busy {
                        until: after(turn.went_wrong(asked)),
                    });
                }
            }
        }
        Err(Refusal::Refused)
    }

    async fn step(&self, address: &Address, ask: &Ask) -> Result<Step, Problem> {
        let mut request = self
            .client
            .get(self.place(address))
            .header(header::ACCEPT, ask.format.accept());
        // The mark belongs to one address, and another one could use the same mark for something else.
        let known = ask.known.as_deref().filter(|_| *address == ask.address);
        if let Some(known) = known {
            request = request.header(header::IF_NONE_MATCH, known);
        }
        let mut response = request.send().await.map_err(|error| Problem::of(&error))?;
        let status = response.status();
        match status {
            StatusCode::NOT_MODIFIED if known.is_some() => return Ok(Step::End(Got::Same)),
            StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT => {
                let target = text(response.headers(), &header::LOCATION);
                return target
                    .map(Step::Goes)
                    .ok_or(Problem::Known(Refusal::Refused));
            }
            StatusCode::NOT_FOUND | StatusCode::GONE => {
                return Err(Problem::Known(Refusal::NotFound));
            }
            StatusCode::TOO_MANY_REQUESTS => return Err(Problem::Overload(pause(&response))),
            _ if status.is_server_error() => return Err(Problem::Overload(pause(&response))),
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED => return Err(Problem::Known(Refusal::NeedsKey)),
            _ => return Err(Problem::Known(Refusal::Refused)),
        }
        let (kind, charset) = content_type(response.headers());
        if !ask.format.is_of(&kind) {
            return Err(Problem::Known(Refusal::WrongType));
        }
        let mark =
            text(response.headers(), &header::ETAG).filter(|mark| mark.len() <= LONGEST_MARK);
        let mut bytes = Vec::new();
        while let Some(part) = response
            .chunk()
            .await
            .map_err(|error| Problem::of(&error))?
        {
            if bytes.len() + part.len() > ask.most {
                return Err(Problem::Known(Refusal::TooLarge));
            }
            bytes.extend_from_slice(&part);
        }
        Ok(Step::End(Got::Fresh(Fresh {
            address: address.clone(),
            bytes,
            charset,
            mark,
        })))
    }

    #[cfg(not(test))]
    #[expect(clippy::unused_self, reason = "the tests ask a server of their own")]
    fn place(&self, address: &Address) -> url::Url {
        address.url().clone()
    }

    #[cfg(test)]
    fn place(&self, address: &Address) -> url::Url {
        let mut url = address.url().clone();
        if let Some(server) = self.server {
            let is_set =
                url.set_scheme("http").is_ok() && url.set_port(Some(server.port())).is_ok();
            assert!(is_set, "a web address can have another port");
        }
        url
    }
}

/// What one answer leads to.
enum Step {
    End(Got),
    Goes(String),
}

/// Why one answer is not good.
enum Problem {
    Known(Refusal),
    /// The service wants a pause, perhaps with its length.
    Overload(Option<Duration>),
}

impl Problem {
    fn of(error: &reqwest::Error) -> Self {
        let mut cause = error.source();
        while let Some(inner) = cause {
            if inner.is::<resolver::NoPublicAddress>() {
                return Self::Known(Refusal::NotPublic);
            }
            cause = inner.source();
        }
        Self::Known(if error.is_timeout() {
            Refusal::TooSlow
        } else if error.is_decode() {
            Refusal::WrongType
        } else {
            Refusal::Unreachable
        })
    }
}

fn client(resolver: PublicOnly) -> Result<Client, reqwest::Error> {
    Client::builder()
        .user_agent(CLIENT_NAME)
        .redirect(redirect::Policy::none())
        .referer(false)
        .no_proxy()
        .connect_timeout(CONNECT)
        .pool_max_idle_per_host(1)
        .dns_resolver(resolver)
        .build()
}

fn after(wait: Duration) -> Timestamp {
    SignedDuration::try_from(wait)
        .ok()
        .and_then(|wait| Timestamp::now().checked_add(wait).ok())
        .unwrap_or(Timestamp::MAX)
}

fn text(headers: &HeaderMap, name: &header::HeaderName) -> Option<String> {
    Some(headers.get(name)?.to_str().ok()?.to_owned())
}

/// The pause that a site asks for, in seconds or as a date.
fn pause(response: &Response) -> Option<Duration> {
    let asked = text(response.headers(), &header::RETRY_AFTER)?;
    if let Ok(seconds) = asked.trim().parse() {
        return Some(Duration::from_secs(seconds));
    }
    let day = jiff::fmt::rfc2822::parse(&asked).ok()?.timestamp();
    Duration::try_from(day.duration_since(Timestamp::now())).ok()
}

/// The type of an answer and the name of its letters, both in lower case.
fn content_type(headers: &HeaderMap) -> (String, Option<String>) {
    let whole = text(headers, &header::CONTENT_TYPE)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut parts = whole.split(';').map(str::trim);
    let kind = parts.next().unwrap_or_default().to_owned();
    let charset = parts
        .find_map(|part| part.strip_prefix("charset="))
        .map(|name| name.trim_matches('"').to_owned())
        .filter(|name| !name.is_empty());
    (kind, charset)
}

#[cfg(test)]
mod tests;
