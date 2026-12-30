//! The public interface of Himalayas, a site with remote jobs of many companies: <https://himalayas.app/api>.
//!
//! Its terms for programs, clause 113 of <https://himalayas.app/terms>, ask for a visible link to the site, for its own
//! link to apply without a change, for few requests, and that a job goes away when it expires.

use std::collections::{BTreeSet, HashSet};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use lg_core::country;
use lg_core::language::Language;
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use super::{Pay, Raw, Unreadable};
use crate::data::number;
use crate::follow::ListError;
use crate::net::{Address, Ask, Asker, Format, Got, Refusal, Sites};
use crate::words::{salary, short};
use crate::{LARGEST_PAGE, Posting};

/// Name of the site.
pub const NAME: &str = "Himalayas";

/// The page of the site for persons.
pub const HOME: &str = "https://himalayas.app";

/// The site gives the same answer for at least this many hours, so asking again before that gives nothing.
pub const KEPT_HOURS: i64 = 1;

/// The most letters of a search.
const MOST_WORDS: usize = 200;

/// The most countries of one job. There are fewer in the world.
const MOST_COUNTRIES: usize = 300;

/// What the person looks for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Search {
    /// Words of the job.
    pub words: String,
    /// The code of the country from where the person would work. Jobs that are open to every country fit too.
    pub country: Option<String>,
    /// Which part of the answer, from 1.
    pub page: u32,
}

/// A remote job of the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteJob {
    /// Name of the job.
    pub title: String,
    /// Name of the company.
    pub company: String,
    /// What it pays, or an empty text.
    pub salary: String,
    /// The codes of the countries from where a person can do it.
    pub countries: BTreeSet<String>,
    /// How many more countries the site names in a way that the app does not know. When there are none and no code
    /// either, the job is open to every country.
    pub others: usize,
    /// The day when the site last changed it.
    pub posted: Option<Date>,
    /// When the job goes away. After it, nobody may show it.
    pub expires: Timestamp,
    /// The link of the site to apply, as the site gives it.
    pub address: Address,
}

/// A job as the site gives it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Given {
    title: String,
    company_name: String,
    employment_type: Option<String>,
    min_salary: Option<Value>,
    max_salary: Option<Value>,
    salary_period: Option<String>,
    currency: Option<String>,
    #[serde(default)]
    location_restrictions: Option<Vec<String>>,
    description: Option<String>,
    pub_date: Option<i64>,
    expiry_date: i64,
    application_link: String,
}

#[derive(Deserialize)]
struct Answer {
    jobs: Vec<Value>,
}

#[derive(Deserialize)]
struct One {
    job: Given,
}

impl Given {
    fn posted(&self) -> Option<Date> {
        let moment = Timestamp::from_second(self.pub_date?).ok()?;
        Some(moment.to_zoned_datetime(TimeZone::UTC).date())
    }

    fn pay(&self) -> Pay {
        let unit = match self.salary_period.as_deref().unwrap_or_default() {
            "weekly" => "week",
            other => other,
        };
        Pay {
            amounts: [
                number(self.min_salary.as_ref()),
                number(self.max_salary.as_ref()),
            ],
            currency: self.currency.clone().unwrap_or_default(),
            unit: unit.to_owned(),
        }
    }

    fn job(self) -> Option<RemoteJob> {
        let title = short(&self.title);
        let Pay {
            amounts,
            currency,
            unit,
        } = self.pay();
        let named = self.location_restrictions.as_deref().unwrap_or_default();
        let named = &named[..named.len().min(MOST_COUNTRIES)];
        let known: Vec<&str> = named
            .iter()
            .filter_map(|name| country::of_name(name))
            .collect();
        Some(RemoteJob {
            salary: salary(amounts, &currency, &unit, Language::of([title.clone()])),
            company: short(&self.company_name),
            others: named.len() - known.len(),
            countries: known.into_iter().map(str::to_owned).collect(),
            posted: self.posted(),
            expires: Timestamp::from_second(self.expiry_date).ok()?,
            address: Address::read(&self.application_link).ok()?,
            title,
        })
        .filter(|job| !job.title.is_empty())
    }

    fn posting(self) -> Posting {
        Raw {
            pay: self.pay(),
            posted: self.posted(),
            title: self.title,
            company: self.company_name,
            places: self.location_restrictions.unwrap_or_default(),
            is_remote: Some(true),
            contract: self.employment_type.into_iter().collect(),
            parts: vec![(String::new(), self.description.unwrap_or_default())],
            ..Raw::default()
        }
        .posting()
    }
}

/// The company and the job of a page of the site, which name one job. Nothing for any other page.
#[must_use]
pub fn job_of(address: &Address) -> Option<String> {
    path(address).map(|parts| parts.join("/"))
}

/// The company and the job of a page of the site.
fn path(address: &Address) -> Option<[&str; 2]> {
    let url = address.url();
    let is_part = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'))
    };
    if !matches!(url.host_str(), Some("himalayas.app" | "www.himalayas.app")) {
        return None;
    }
    let parts: Vec<&str> = url.path().trim_end_matches('/').split('/').collect();
    match parts[..] {
        ["", "companies", company, "jobs", job] if is_part(company) && is_part(job) => {
            Some([company, job])
        }
        _ => None,
    }
}

/// Where a program asks for the job of a page.
pub(crate) fn asked(address: &Address) -> Option<Address> {
    let [company, job] = path(address)?;
    Address::read(&format!("{HOME}/jobs/api/companies/{company}/jobs/{job}")).ok()
}

/// Reads one job, with its link to apply. Nothing when it expired before a moment.
pub(crate) fn read_job(
    bytes: &[u8],
    now: Timestamp,
) -> Result<Option<(Address, Posting)>, Unreadable> {
    let One { job } = serde_json::from_slice(bytes).map_err(|_| Unreadable)?;
    let address = Address::read(&job.application_link).map_err(|_| Unreadable)?;
    let expires = Timestamp::from_second(job.expiry_date).map_err(|_| Unreadable)?;
    Ok((expires > now).then(|| (address, job.posting())))
}

/// The address of a search, the newest jobs first.
fn address(search: &Search) -> Result<Address, Refusal> {
    let page = search.page.max(1).to_string();
    let words: String = search.words.trim().chars().take(MOST_WORDS).collect();
    let mut asked = vec![("sort", "recent"), ("page", page.as_str())];
    asked.extend((!words.is_empty()).then_some(("q", words.as_str())));
    let code = search.country.as_deref().and_then(country::code);
    asked.extend(code.map(|code| ("country", code)));
    let url = Url::parse_with_params(&format!("{HOME}/jobs/api/search"), asked)
        .map_err(|_| Refusal::BadAddress)?;
    Address::read(url.as_str())
}

/// The jobs of one part of an answer, each one once, without those that could not be read. Nothing when there are no
/// more parts.
fn read(bytes: &[u8]) -> Result<Option<Vec<RemoteJob>>, Unreadable> {
    let Answer { jobs } = serde_json::from_slice(bytes).map_err(|_| Unreadable)?;
    if jobs.is_empty() {
        return Ok(None);
    }
    let all = jobs.len();
    let read: Vec<RemoteJob> = jobs
        .into_iter()
        .filter_map(|job| serde_json::from_value::<Given>(job).ok()?.job())
        .collect();
    // An answer where nothing can be read has another shape. It is not an answer without jobs.
    if read.is_empty() && all > 0 {
        return Err(Unreadable);
    }
    let mut there = HashSet::new();
    let read = read
        .into_iter()
        .filter(|job| there.insert(job.address.clone()))
        .collect();
    Ok(Some(read))
}

/// Asks the site for one part of a search, because the person wants it now. Nothing when there are no more parts.
///
/// # Errors
///
/// Fails when the site does not give an answer that can be read.
pub async fn search(net: &dyn Sites, search: &Search) -> Result<Option<Vec<RemoteJob>>, ListError> {
    let ask = Ask {
        address: address(search)?,
        format: Format::Json,
        most: LARGEST_PAGE,
        known: None,
        asker: Asker::Person,
    };
    match net.get(&ask).await? {
        Got::Fresh(fresh) => read(&fresh.bytes).map_err(|_| ListError::Unreadable),
        // Nothing was known, so nothing can be the same.
        Got::Same => Err(ListError::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = r#"{"title":"Agente de soporte","companyName":"Nube Azul","employmentType":"Part Time",
        "minSalary":900,"maxSalary":1200,"salaryPeriod":"weekly","currency":"USD",
        "locationRestrictions":["Mexico","Argentina","Nowhere"],"description":"<p>Respondes a los clientes.</p>",
        "pubDate":1797564932,"expiryDate":1802748932,
        "applicationLink":"https://himalayas.app/companies/nube-azul/jobs/agente?utm_source=api"}"#;

    fn page(text: &str) -> Address {
        Address::read(text).expect("the address is good")
    }

    fn moment(text: &str) -> Timestamp {
        text.parse().expect("a moment")
    }

    #[test]
    fn a_search_asks_for_the_newest_jobs_and_only_what_the_person_wrote() {
        let words = "atención & ventas #1 ".to_owned();
        let search = |country: Option<&str>| Search {
            words: words.clone(),
            country: country.map(str::to_owned),
            page: 2,
        };
        assert_eq!(
            address(&search(Some("MX"))).expect("an address").as_str(),
            "https://himalayas.app/jobs/api/search?sort=recent&page=2&q=atenci%C3%B3n+%26+ventas+%231&country=MX"
        );
        let strange = address(&search(Some("MX&page=9"))).expect("an address");
        assert!(!strange.as_str().contains("country"));
        let nothing = address(&Search::default()).expect("an address");
        assert_eq!(
            nothing.as_str(),
            "https://himalayas.app/jobs/api/search?sort=recent&page=1"
        );
    }

    #[test]
    fn a_job_keeps_the_link_of_the_site_and_names_who_can_do_it() {
        let answer = format!(r#"{{"jobs":[{JOB},{JOB},{{"title":"Broken"}}]}}"#);
        let jobs = read(answer.as_bytes()).expect("an answer").expect("jobs");
        let [job] = &jobs[..] else {
            panic!("one job can be read: {jobs:?}")
        };
        assert_eq!(job.title, "Agente de soporte");
        assert_eq!(job.salary, "900 - 1,200 USD / semana");
        assert_eq!(job.countries, ["AR".to_owned(), "MX".to_owned()].into());
        assert_eq!(job.others, 1);
        assert_eq!(job.posted, Some(jiff::civil::date(2026, 12, 18)));
        assert_eq!(
            job.address.as_str(),
            "https://himalayas.app/companies/nube-azul/jobs/agente?utm_source=api"
        );
    }

    #[test]
    fn an_empty_part_is_the_end_and_a_strange_one_is_an_error() {
        assert_eq!(read(br#"{"jobs":[]}"#), Ok(None));
        assert_eq!(read(br#"{"jobs":[{"name":"x"}]}"#), Err(Unreadable));
        assert_eq!(read(b"<html>"), Err(Unreadable));
    }

    #[test]
    fn a_page_of_a_job_is_asked_through_the_interface_for_programs() {
        let asked = |text: &str| asked(&page(text)).map(|one| one.as_str().to_owned());
        assert_eq!(
            asked("https://himalayas.app/companies/nube-azul/jobs/agente?utm_source=api")
                .as_deref(),
            Some("https://himalayas.app/jobs/api/companies/nube-azul/jobs/agente")
        );
        for other in [
            "https://himalayas.app/companies/nube-azul",
            "https://himalayas.app/companies/nube%2Fazul/jobs/agente",
            "https://himalayas.example/companies/nube-azul/jobs/agente",
        ] {
            assert_eq!(asked(other), None, "{other}");
        }
    }

    #[test]
    fn one_job_is_read_until_it_expires() {
        let answer = format!(r#"{{"job":{JOB}}}"#);
        let read = |now| read_job(answer.as_bytes(), moment(now)).expect("an answer");
        let (address, posting) = read("2026-12-26T00:00:00Z").expect("a job");
        assert_eq!(address.url().query(), Some("utm_source=api"));
        assert_eq!(posting.place, "Remoto; Mexico; Argentina; Nowhere");
        assert_eq!(posting.contract, "Medio tiempo");
        assert_eq!(posting.text, "Respondes a los clientes.");
        assert_eq!(read("2027-12-26T00:00:00Z"), None);
    }
}
