//! The boards of companies in known form systems, and the addresses where a program can read them.

use std::collections::BTreeSet;

use url::Url;

use crate::net::{Address, Format, Refusal};

/// The longest name of a board or a job in an address.
const LONGEST_NAME: usize = 200;

/// The longest part of a host name.
const LONGEST_LABEL: usize = 63;

/// A form system that gives its open jobs to programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum System {
    /// Greenhouse.
    Greenhouse,
    /// Lever.
    Lever,
    /// Ashby.
    Ashby,
    /// SmartRecruiters.
    SmartRecruiters,
    /// Workable.
    Workable,
    /// Recruitee.
    Recruitee,
    /// Personio.
    Personio,
}

/// Every system, with its name in the data of the app.
const SYSTEMS: [(System, &str); 7] = [
    (System::Ashby, "ashby"),
    (System::Greenhouse, "greenhouse"),
    (System::Lever, "lever"),
    (System::Personio, "personio"),
    (System::Recruitee, "recruitee"),
    (System::SmartRecruiters, "smartrecruiters"),
    (System::Workable, "workable"),
];

impl System {
    /// Every system.
    pub fn all() -> impl Iterator<Item = Self> {
        SYSTEMS.iter().map(|(system, _)| *system)
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        SYSTEMS
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(system, _)| *system)
    }

    /// The name that the company of the system uses.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Greenhouse => "Greenhouse",
            Self::Lever => "Lever",
            Self::Ashby => "Ashby",
            Self::SmartRecruiters => "SmartRecruiters",
            Self::Workable => "Workable",
            Self::Recruitee => "Recruitee",
            Self::Personio => "Personio",
        }
    }
}

/// Which of the separate places of a system has a board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    /// The usual one.
    #[default]
    Main,
    /// The second one: the European one of Greenhouse and Lever, and the `.com` of Personio.
    Other,
}

impl Place {
    const fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Other => "other",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        [Self::Main, Self::Other]
            .into_iter()
            .find(|place| place.name() == name)
    }
}

/// The board of a company.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Board {
    system: System,
    place: Place,
    /// As it is written in an address, so it is never encoded twice.
    name: String,
}

/// What a link of a known system leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The board of the company.
    pub board: Board,
    /// The job, as the system names it in an address.
    pub job: Option<String>,
}

/// Whether a text is exactly one part of a path, already encoded, that cannot lead to another place.
fn is_part(text: &str) -> bool {
    if text.is_empty() || text.len() > LONGEST_NAME {
        return false;
    }
    let mut rest = text.bytes();
    let mut has_name = false;
    while let Some(byte) = rest.next() {
        match byte {
            b'%' => {
                let digit = |byte: Option<u8>| char::from(byte?).to_digit(16);
                let (Some(high), Some(low)) = (digit(rest.next()), digit(rest.next())) else {
                    return false;
                };
                // An encoded control sign, point, slash, percent sign or backslash is a trick.
                if matches!(high * 16 + low, 0..=0x1f | 0x25 | 0x2e | 0x2f | 0x5c | 0x7f) {
                    return false;
                }
                has_name = true;
            }
            b'.' => {}
            b'-' | b'_' | b'~' | b'+' | b'&' | b'\'' | b'(' | b')' | b',' => has_name = true,
            _ if byte.is_ascii_alphanumeric() => has_name = true,
            _ => return false,
        }
    }
    has_name
}

/// Whether a text is exactly one part of a host name.
fn is_label(text: &str) -> bool {
    (1..=LONGEST_LABEL).contains(&text.len())
        && !text.starts_with('-')
        && !text.ends_with('-')
        && text
            .bytes()
            .all(|byte| byte == b'-' || byte.is_ascii_digit() || byte.is_ascii_lowercase())
}

impl Board {
    /// The board with this name, as it is written in an address.
    ///
    /// # Errors
    ///
    /// Fails when the name could lead to another place.
    pub fn new(system: System, place: Place, name: &str) -> Result<Self, Refusal> {
        let is_good = match system {
            System::Recruitee | System::Personio => is_label(name),
            _ => is_part(name),
        };
        if !is_good {
            return Err(Refusal::BadAddress);
        }
        Ok(Self {
            system,
            place,
            name: name.to_owned(),
        })
    }

    /// The system of the board.
    #[must_use]
    pub const fn system(&self) -> System {
        self.system
    }

    /// Which of the two places of its system has the board.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }

    /// The board in one text, such as `lever/main/nube`.
    #[must_use]
    pub fn key(&self) -> String {
        let system = SYSTEMS
            .iter()
            .find(|(system, _)| *system == self.system)
            .map_or("", |(_, name)| name);
        format!("{system}/{}/{}", self.place.name(), self.name)
    }

    /// Reads the text that [`Board::key`] writes.
    #[must_use]
    pub fn of_key(key: &str) -> Option<Self> {
        let mut parts = key.splitn(3, '/');
        let (system, place, name) = (parts.next()?, parts.next()?, parts.next()?);
        Self::new(System::named(system)?, Place::named(place)?, name).ok()
    }

    /// The name of the board in an address.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The name of the board in words, for a company whose own name is not known.
    #[must_use]
    pub fn words(&self) -> String {
        // The reader of forms also undoes the signs that an address cannot have.
        let name = url::form_urlencoded::parse(self.name.as_bytes())
            .next()
            .map_or_else(String::new, |(name, _)| name.into_owned());
        name.replace(['-', '_'], " ")
    }

    /// The page of the board, for a person.
    ///
    /// # Errors
    ///
    /// Fails when the address is not good, which `new` already prevents.
    pub fn home(&self) -> Result<Address, Refusal> {
        let name = &self.name;
        let is_main = self.place == Place::Main;
        Address::read(&match self.system {
            System::Greenhouse if is_main => format!("https://job-boards.greenhouse.io/{name}"),
            System::Greenhouse => format!("https://job-boards.eu.greenhouse.io/{name}"),
            System::Lever if is_main => format!("https://jobs.lever.co/{name}"),
            System::Lever => format!("https://jobs.eu.lever.co/{name}"),
            System::Ashby => format!("https://jobs.ashbyhq.com/{name}"),
            System::SmartRecruiters => format!("https://jobs.smartrecruiters.com/{name}"),
            System::Workable => format!("https://apply.workable.com/{name}"),
            System::Recruitee => format!("https://{name}.recruitee.com"),
            System::Personio if is_main => format!("https://{name}.jobs.personio.de"),
            System::Personio => format!("https://{name}.jobs.personio.com"),
        })
    }

    /// The page of a job, for a person.
    ///
    /// # Errors
    ///
    /// Fails when the name of the job could lead to another place.
    pub fn page(&self, job: &str) -> Result<Address, Refusal> {
        if !is_part(job) {
            return Err(Refusal::BadAddress);
        }
        let home = self.home()?;
        let home = home.as_str().trim_end_matches('/');
        let between = match self.system {
            System::Greenhouse => "/jobs/",
            System::Workable => "/j/",
            System::Recruitee => "/o/",
            System::Personio => "/job/",
            System::Lever | System::Ashby | System::SmartRecruiters => "/",
        };
        Address::read(&format!("{home}{between}{job}"))
    }

    /// The type of data that the system answers.
    #[must_use]
    pub const fn format(&self) -> Format {
        match self.system {
            System::Personio => Format::Xml,
            _ => Format::Json,
        }
    }

    /// Where a program reads the open jobs of the board, without their texts when the system can leave them out. A long
    /// list has parts, and the next one starts at `start`.
    ///
    /// # Errors
    ///
    /// Fails when the address is not good, which `new` already prevents.
    pub fn list(&self, start: usize) -> Result<Address, Refusal> {
        let name = &self.name;
        let is_main = self.place == Place::Main;
        Address::read(&match self.system {
            System::Greenhouse => format!("{}/{name}/jobs", Self::GREENHOUSE),
            System::Lever => format!("{}/{name}?mode=json", self.lever()),
            System::Ashby => format!(
                "https://api.ashbyhq.com/posting-api/job-board/{name}?includeCompensation=true"
            ),
            System::SmartRecruiters => {
                format!(
                    "https://api.smartrecruiters.com/v1/companies/{name}/postings?limit=100&offset={start}"
                )
            }
            System::Workable => {
                format!("https://apply.workable.com/api/v1/widget/accounts/{name}")
            }
            System::Recruitee => format!("https://{name}.recruitee.com/api/offers/"),
            System::Personio if is_main => format!("https://{name}.jobs.personio.de/xml"),
            System::Personio => format!("https://{name}.jobs.personio.com/xml"),
        })
    }

    /// Where a program reads one job with its text. Some systems only have the whole list.
    ///
    /// # Errors
    ///
    /// Fails when the name of the job could lead to another place.
    pub fn job(&self, job: &str) -> Result<Address, Refusal> {
        if !is_part(job) {
            return Err(Refusal::BadAddress);
        }
        let name = &self.name;
        Address::read(&match self.system {
            System::Greenhouse => format!("{}/{name}/jobs/{job}", Self::GREENHOUSE),
            System::Lever => format!("{}/{name}/{job}", self.lever()),
            System::SmartRecruiters => {
                format!("https://api.smartrecruiters.com/v1/companies/{name}/postings/{job}")
            }
            System::Recruitee => format!("https://{name}.recruitee.com/api/offers/{job}"),
            System::Workable => {
                format!("https://apply.workable.com/api/v1/widget/accounts/{name}?details=true")
            }
            System::Ashby | System::Personio => return self.list(0),
        })
    }

    /// Where Greenhouse gives its data. The boards with a page in Europe are there too, and have no host of their own.
    const GREENHOUSE: &str = "https://boards-api.greenhouse.io/v1/boards";

    const fn lever(&self) -> &'static str {
        match self.place {
            Place::Main => "https://api.lever.co/v0/postings",
            Place::Other => "https://api.eu.lever.co/v0/postings",
        }
    }
}

/// The hosts that give the open jobs of companies, in the order of the alphabet. In a system where each company has a
/// host of its own, `company` stands for its name.
#[must_use]
pub fn hosts() -> Vec<String> {
    let boards = System::all().flat_map(|system| {
        [Place::Main, Place::Other].map(|place| Board::new(system, place, "company"))
    });
    let hosts: BTreeSet<String> = boards
        .filter_map(|board| board.and_then(|board| board.list(0)).ok())
        .filter_map(|address| address.url().host_str().map(str::to_owned))
        .collect();
    hosts.into_iter().collect()
}

/// The value of a name after the question mark.
fn value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.into_owned())
}

/// Reads a link of a known system. Nothing when it is of another site, or of a page that is not a board or a job.
#[must_use]
pub fn link(address: &Address) -> Option<Link> {
    let url = address.url();
    let host = url.host_str()?.trim_end_matches('.');
    let parts: Vec<&str> = url
        .path_segments()?
        .filter(|part| !part.is_empty())
        .collect();
    let found = |system, place, name: &str, job: Option<&str>| {
        // A link with a strange job is not a link to the whole board.
        if job.is_some_and(|job| !is_part(job)) {
            return None;
        }
        Some(Link {
            board: Board::new(system, place, name).ok()?,
            job: job.map(str::to_owned),
        })
    };
    let greenhouse = |place| match parts.as_slice() {
        ["embed", "job_app"] => {
            let (name, job) = (value(url, "for")?, value(url, "token")?);
            found(System::Greenhouse, place, &name, Some(&job))
        }
        ["embed", "job_board"] => found(System::Greenhouse, place, &value(url, "for")?, None),
        ["embed", ..] => None,
        [name] => found(System::Greenhouse, place, name, None),
        [name, "jobs", job, ..] => found(System::Greenhouse, place, name, Some(job)),
        _ => None,
    };
    let by_path = |system, place| match parts.as_slice() {
        [name] => found(system, place, name, None),
        [name, job, ..] => found(system, place, name, Some(job)),
        [] => None,
    };
    match host {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" => greenhouse(Place::Main),
        "boards.eu.greenhouse.io" | "job-boards.eu.greenhouse.io" => greenhouse(Place::Other),
        "jobs.lever.co" => by_path(System::Lever, Place::Main),
        "jobs.eu.lever.co" => by_path(System::Lever, Place::Other),
        "jobs.ashbyhq.com" => by_path(System::Ashby, Place::Main),
        "jobs.smartrecruiters.com" | "careers.smartrecruiters.com" => match parts.as_slice() {
            [name] => found(System::SmartRecruiters, Place::Main, name, None),
            [name, job, ..] => {
                // The title follows the number of the job: `744000012345-analyst`.
                let number = job.split('-').next()?;
                // Other pages of the site have words there: `oneclick-ui/company/...`.
                let is_job = number.starts_with(|sign: char| sign.is_ascii_digit());
                is_job.then(|| found(System::SmartRecruiters, Place::Main, name, Some(number)))?
            }
            [] => None,
        },
        "apply.workable.com" => match parts.as_slice() {
            ["api" | "j", ..] => None,
            [name] => found(System::Workable, Place::Main, name, None),
            [name, "j", job, ..] => found(System::Workable, Place::Main, name, Some(job)),
            _ => None,
        },
        _ => {
            let own = |system, place, name: &str, word: &str| match parts.as_slice() {
                [] => found(system, place, name, None),
                [first, job, ..] if *first == word => found(system, place, name, Some(job)),
                _ => None,
            };
            if let Some(name) = host.strip_suffix(".recruitee.com") {
                own(System::Recruitee, Place::Main, name, "o")
            } else if let Some(name) = host.strip_suffix(".jobs.personio.de") {
                own(System::Personio, Place::Main, name, "job")
            } else if let Some(name) = host.strip_suffix(".jobs.personio.com") {
                own(System::Personio, Place::Other, name, "job")
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<(System, Place, String, Option<String>)> {
        let link = link(&Address::read(text).ok()?)?;
        let Board {
            system,
            place,
            name,
        } = link.board;
        Some((system, place, name, link.job))
    }

    #[test]
    fn a_link_to_a_job_is_read_in_each_system() {
        for (text, system, place, name, job) in [
            (
                "https://boards.greenhouse.io/nube/jobs/42",
                System::Greenhouse,
                Place::Main,
                "nube",
                "42",
            ),
            (
                "https://job-boards.greenhouse.io/nube/jobs/42?gh_src=a",
                System::Greenhouse,
                Place::Main,
                "nube",
                "42",
            ),
            (
                "https://job-boards.eu.greenhouse.io/nube/jobs/42",
                System::Greenhouse,
                Place::Other,
                "nube",
                "42",
            ),
            (
                "https://boards.greenhouse.io/embed/job_app?for=nube&token=42",
                System::Greenhouse,
                Place::Main,
                "nube",
                "42",
            ),
            (
                "https://jobs.lever.co/nube/a-1/apply",
                System::Lever,
                Place::Main,
                "nube",
                "a-1",
            ),
            (
                "https://jobs.eu.lever.co/nube/a-1",
                System::Lever,
                Place::Other,
                "nube",
                "a-1",
            ),
            (
                "https://jobs.ashbyhq.com/Nube%20Azul/a-1/application",
                System::Ashby,
                Place::Main,
                "Nube%20Azul",
                "a-1",
            ),
            (
                "https://jobs.smartrecruiters.com/NubeAzul/7440-analyst",
                System::SmartRecruiters,
                Place::Main,
                "NubeAzul",
                "7440",
            ),
            (
                "https://apply.workable.com/nube/j/AB12/",
                System::Workable,
                Place::Main,
                "nube",
                "AB12",
            ),
            (
                "https://nube.recruitee.com/o/analyst",
                System::Recruitee,
                Place::Main,
                "nube",
                "analyst",
            ),
            (
                "https://nube.jobs.personio.de/job/42?language=en",
                System::Personio,
                Place::Main,
                "nube",
                "42",
            ),
            (
                "https://nube.jobs.personio.com/job/42",
                System::Personio,
                Place::Other,
                "nube",
                "42",
            ),
        ] {
            let expected = (system, place, name.to_owned(), Some(job.to_owned()));
            assert_eq!(read(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn every_system_says_which_hosts_the_app_asks() {
        assert_eq!(
            hosts(),
            [
                "api.ashbyhq.com",
                "api.eu.lever.co",
                "api.lever.co",
                "api.smartrecruiters.com",
                "apply.workable.com",
                "boards-api.greenhouse.io",
                "company.jobs.personio.com",
                "company.jobs.personio.de",
                "company.recruitee.com",
            ]
        );
    }

    #[test]
    fn a_link_to_a_board_has_no_job() {
        for text in [
            "https://boards.greenhouse.io/nube",
            "https://jobs.lever.co/nube/",
            "https://jobs.ashbyhq.com/nube",
            "https://careers.smartrecruiters.com/nube",
            "https://apply.workable.com/nube/",
            "https://nube.recruitee.com/",
            "https://nube.jobs.personio.de/",
        ] {
            let link = read(text);
            assert!(
                matches!(&link, Some((_, _, name, None)) if name == "nube"),
                "{text}: {link:?}"
            );
        }
    }

    #[test]
    fn a_page_that_is_not_a_board_or_a_job_is_not_read() {
        for text in [
            "https://example.com/nube/jobs/42",
            "https://boards.greenhouse.io/",
            "https://jobs.smartrecruiters.com/oneclick-ui/company/NubeAzul/publication/abc",
            "https://boards.greenhouse.io/embed/other?for=nube",
            "https://apply.workable.com/api/v1",
            "https://a.b.recruitee.com/o/analyst",
            "https://recruitee.com/o/analyst",
            "https://nube.recruitee.com/privacy",
            "https://boards.greenhouse.io.example.com/nube/jobs/42",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_name_cannot_lead_to_another_place() {
        for name in [
            "", ".", "..", "a/b", "a?b", "a#b", "%2e%2e", "a%2Fb", "a%5cb", "a%00", "a%", "a b",
            "ñ",
        ] {
            assert!(
                Board::new(System::Lever, Place::Main, name).is_err(),
                "{name}"
            );
        }
        for name in ["", "a.b", "a/b", "-a", "a-", "A", "a_b", "a@b", "a:1"] {
            assert!(
                Board::new(System::Recruitee, Place::Main, name).is_err(),
                "{name}"
            );
        }
        let board = Board::new(System::Lever, Place::Main, "nube");
        for job in ["", "..", "a/b", "%2e%2e", "a?b"] {
            let address = board.clone().and_then(|board| board.job(job));
            assert_eq!(address, Err(Refusal::BadAddress), "{job}");
        }
    }

    #[test]
    fn the_addresses_of_a_board_are_of_its_system() {
        let board = Board::new(System::Ashby, Place::Main, "Nube%20Azul");
        let list = board.clone().and_then(|board| board.list(0));
        assert_eq!(
            list.map(|one| one.as_str().to_owned()),
            Ok("https://api.ashbyhq.com/posting-api/job-board/Nube%20Azul?includeCompensation=true".to_owned())
        );
        assert_eq!(
            board.clone().and_then(|board| board.job("a-1")),
            board.and_then(|board| board.list(0))
        );

        let board = Board::new(System::Greenhouse, Place::Other, "nube");
        let job = board.and_then(|board| board.job("42")).ok();
        assert_eq!(
            job.map(|one| one.as_str().to_owned()).as_deref(),
            Some("https://boards-api.greenhouse.io/v1/boards/nube/jobs/42")
        );
    }
}
