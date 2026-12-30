//! The answers in JSON. Each job is read alone, so a strange one does not hide the others.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Answer, Pay, Raw, System, Unreadable};
use crate::data::{day, number};
use crate::words::{join, short};

/// A text that a system can leave out or write as `null`.
type Text = Option<String>;

fn text(value: Text) -> String {
    value.unwrap_or_default()
}

fn day_of(value: Text) -> Option<Date> {
    day(&value?)
}

/// Joins the parts of one place.
fn place(parts: impl IntoIterator<Item = Text>) -> String {
    join(parts.into_iter().flatten(), ", ")
}

/// Reads the jobs one by one.
fn each<T: DeserializeOwned + Into<Raw>>(values: Vec<Value>) -> Answer {
    let mut answer = Answer::default();
    for value in values {
        match serde_json::from_value::<T>(value) {
            Ok(job) => answer.jobs.push(job.into()),
            Err(_) => answer.unreadable += 1,
        }
    }
    answer
}

/// The jobs in the first of these fields, or the whole answer when it is one job.
fn jobs_in(answer: Value, field: &str) -> Result<Vec<Value>, Unreadable> {
    match answer {
        Value::Object(mut fields) => match fields.remove(field) {
            Some(Value::Array(jobs)) => Ok(jobs),
            Some(_) => Err(Unreadable),
            None if fields.contains_key("id") => Ok(vec![Value::Object(fields)]),
            None => Err(Unreadable),
        },
        _ => Err(Unreadable),
    }
}

/// Reads a list of jobs or one job of a system.
pub(super) fn read(system: System, bytes: &[u8]) -> Result<Answer, Unreadable> {
    let mut answer: Value = serde_json::from_slice(bytes).map_err(|_| Unreadable)?;
    match system {
        System::Greenhouse => Ok(each::<Greenhouse>(jobs_in(answer, "jobs")?)),
        System::Lever => match answer {
            Value::Array(jobs) => Ok(each::<Lever>(jobs)),
            Value::Object(ref job) if job.contains_key("id") => Ok(each::<Lever>(vec![answer])),
            _ => Err(Unreadable),
        },
        System::Ashby => {
            let mut jobs = jobs_in(answer, "jobs")?;
            // The company does not show these ones.
            jobs.retain(|job| job.get("isListed") != Some(&Value::Bool(false)));
            Ok(each::<Ashby>(jobs))
        }
        System::SmartRecruiters => {
            let count = |field| usize::try_from(answer.get(field)?.as_u64()?).ok();
            let (start, total) = (
                count("offset").unwrap_or(0),
                count("totalFound").unwrap_or(0),
            );
            let mut jobs = jobs_in(answer, "content")?;
            let end = start.saturating_add(jobs.len());
            // An empty part before the end is a fault of the site, and the jobs after it are not closed.
            let is_cut = jobs.is_empty() && end < total;
            jobs.retain(|job| job.get("active") != Some(&Value::Bool(false)));
            let mut read = each::<Smart>(jobs);
            if is_cut {
                read.unreadable += 1;
            } else {
                read.next = (end < total).then_some(end);
            }
            Ok(read)
        }
        System::Workable => {
            let company = answer
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let company = short(company);
            let mut read = each::<Workable>(jobs_in(answer, "jobs")?);
            for job in &mut read.jobs {
                job.company.clone_from(&company);
            }
            Ok(read)
        }
        System::Recruitee => {
            let one = answer
                .as_object_mut()
                .and_then(|fields| fields.remove("offer"));
            let jobs = one.map_or_else(|| jobs_in(answer, "offers"), |job| Ok(vec![job]))?;
            Ok(each::<Recruitee>(jobs))
        }
        System::Personio => Err(Unreadable),
    }
}

#[derive(Deserialize)]
struct Named {
    name: Text,
}

#[derive(Deserialize)]
struct Greenhouse {
    id: u64,
    title: String,
    location: Option<Named>,
    absolute_url: Text,
    company_name: Text,
    first_published: Text,
    application_deadline: Text,
    content: Text,
}

impl From<Greenhouse> for Raw {
    fn from(job: Greenhouse) -> Self {
        Self {
            id: job.id.to_string(),
            title: job.title,
            company: text(job.company_name),
            places: job.location.and_then(|one| one.name).into_iter().collect(),
            posted: day_of(job.first_published),
            closes: day_of(job.application_deadline),
            address: text(job.absolute_url),
            parts: vec![(String::new(), text(job.content))],
            ..Self::default()
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lever {
    id: String,
    text: String,
    categories: Option<LeverCategories>,
    country: Text,
    workplace_type: Text,
    created_at: Option<i64>,
    description: Text,
    #[serde(default)]
    lists: Vec<LeverList>,
    additional: Text,
    hosted_url: Text,
    salary_range: Option<LeverSalary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeverCategories {
    commitment: Text,
    location: Text,
    all_locations: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct LeverList {
    text: Text,
    content: Text,
}

#[derive(Deserialize)]
struct LeverSalary {
    min: Option<Value>,
    max: Option<Value>,
    currency: Text,
    interval: Text,
}

impl From<Lever> for Raw {
    fn from(job: Lever) -> Self {
        let mut raw = Self {
            id: job.id,
            title: job.text,
            countries: job.country.into_iter().collect(),
            is_remote: match job.workplace_type.as_deref() {
                Some("remote") => Some(true),
                Some("onsite" | "on-site" | "hybrid") => Some(false),
                _ => None,
            },
            posted: job
                .created_at
                .and_then(|time| Timestamp::from_millisecond(time).ok())
                .map(|time| TimeZone::UTC.to_datetime(time).date()),
            address: text(job.hosted_url),
            parts: vec![(String::new(), text(job.description))],
            ..Self::default()
        };
        if let Some(categories) = job.categories {
            raw.contract.extend(categories.commitment);
            let all = categories.all_locations.unwrap_or_default();
            raw.places = if all.is_empty() {
                categories.location.into_iter().collect()
            } else {
                all
            };
        }
        // The items have no list around them.
        raw.parts.extend(
            job.lists
                .into_iter()
                .map(|list| (text(list.text), text(list.content))),
        );
        raw.parts.push((String::new(), text(job.additional)));
        if let Some(salary) = job.salary_range {
            raw.pay = Pay {
                amounts: [number(salary.min.as_ref()), number(salary.max.as_ref())],
                currency: text(salary.currency),
                // It is written as `per-year-salary`.
                unit: text(salary.interval)
                    .split('-')
                    .nth(1)
                    .unwrap_or_default()
                    .to_owned(),
            };
        }
        raw
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ashby {
    id: String,
    title: String,
    location: Text,
    address: Option<AshbyAddress>,
    #[serde(default)]
    secondary_locations: Vec<AshbyPlace>,
    employment_type: Text,
    is_remote: Option<bool>,
    workplace_type: Text,
    published_at: Text,
    job_url: Text,
    description_html: Text,
    compensation: Option<AshbyPay>,
}

#[derive(Deserialize)]
struct AshbyPlace {
    location: Text,
    address: Option<AshbyAddress>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AshbyAddress {
    postal_address: Option<AshbyPostal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AshbyPostal {
    address_country: Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AshbyPay {
    compensation_tier_summary: Text,
    scrapeable_compensation_salary_summary: Text,
}

impl From<Ashby> for Raw {
    fn from(job: Ashby) -> Self {
        let others = job.secondary_locations.into_iter();
        let all = std::iter::once((job.location, job.address))
            .chain(others.map(|place| (place.location, place.address)));
        let places = all
            .filter_map(|(name, address)| {
                let name = name?;
                let country = address
                    .and_then(|address| address.postal_address)
                    .and_then(|address| address.address_country)
                    .filter(|country| !name.contains(country.as_str()));
                Some(place([Some(name), country]))
            })
            .collect();
        Self {
            id: job.id,
            title: job.title,
            places,
            // A job with some days in the office is marked as remote too.
            is_remote: match job.workplace_type.as_deref() {
                None | Some("Remote") => job.is_remote,
                Some(_) => Some(false),
            },
            contract: job.employment_type.into_iter().collect(),
            salary: text(job.compensation.and_then(|pay| {
                pay.scrapeable_compensation_salary_summary
                    .or(pay.compensation_tier_summary)
            })),
            posted: day_of(job.published_at),
            address: text(job.job_url),
            parts: vec![(String::new(), text(job.description_html))],
            ..Self::default()
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Smart {
    id: String,
    name: String,
    company: Option<Named>,
    location: Option<SmartPlace>,
    released_date: Text,
    type_of_employment: Option<SmartLabel>,
    posting_url: Text,
    job_ad: Option<SmartAd>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SmartPlace {
    city: Text,
    region: Text,
    country: Text,
    remote: Option<bool>,
    full_location: Text,
}

#[derive(Deserialize)]
struct SmartLabel {
    label: Text,
}

#[derive(Deserialize)]
struct SmartAd {
    sections: SmartSections,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SmartSections {
    company_description: Option<SmartSection>,
    job_description: Option<SmartSection>,
    qualifications: Option<SmartSection>,
    additional_information: Option<SmartSection>,
}

#[derive(Deserialize)]
struct SmartSection {
    title: Text,
    text: Text,
}

impl From<Smart> for Raw {
    fn from(job: Smart) -> Self {
        let mut raw = Self {
            id: job.id,
            title: job.name,
            company: text(job.company.and_then(|company| company.name)),
            contract: job
                .type_of_employment
                .and_then(|kind| kind.label)
                .into_iter()
                .collect(),
            posted: day_of(job.released_date),
            address: text(job.posting_url),
            ..Self::default()
        };
        if let Some(found) = job.location {
            // A place without a region leaves its comma.
            let name = found.full_location.map_or_else(
                || place([found.city, found.region]),
                |name| place(name.split(',').map(|part| Some(part.trim().to_owned()))),
            );
            raw.places.push(name);
            raw.countries.extend(found.country);
            raw.is_remote = found.remote;
        }
        if let Some(ad) = job.job_ad {
            let sections = ad.sections;
            raw.parts = [
                sections.company_description,
                sections.job_description,
                sections.qualifications,
                sections.additional_information,
            ]
            .into_iter()
            .flatten()
            .map(|section| (text(section.title), text(section.text)))
            .collect();
        }
        raw
    }
}

#[derive(Deserialize)]
struct Workable {
    shortcode: String,
    title: String,
    url: Text,
    employment_type: Text,
    telecommuting: Option<bool>,
    #[serde(default)]
    locations: Vec<WorkablePlace>,
    published_on: Text,
    description: Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkablePlace {
    country: Text,
    country_code: Text,
    city: Text,
    region: Text,
    hidden: Option<bool>,
}

impl From<Workable> for Raw {
    fn from(job: Workable) -> Self {
        let mut raw = Self {
            id: job.shortcode,
            title: job.title,
            is_remote: job.telecommuting,
            contract: job.employment_type.into_iter().collect(),
            posted: day_of(job.published_on),
            address: text(job.url),
            parts: vec![(String::new(), text(job.description))],
            ..Self::default()
        };
        for found in job.locations {
            if found.hidden != Some(true) {
                raw.places
                    .push(place([found.city, found.region, found.country]));
                raw.countries.extend(found.country_code);
            }
        }
        raw
    }
}

#[derive(Deserialize)]
struct Recruitee {
    slug: String,
    title: String,
    company_name: Text,
    #[serde(default)]
    locations: Vec<RecruiteePlace>,
    remote: Option<bool>,
    employment_type_code: Text,
    salary: Option<RecruiteePay>,
    published_at: Text,
    close_at: Text,
    careers_url: Text,
    description: Text,
    requirements: Text,
}

#[derive(Deserialize)]
struct RecruiteePlace {
    city: Text,
    state: Text,
    country: Text,
    country_code: Text,
}

#[derive(Deserialize)]
struct RecruiteePay {
    min: Option<Value>,
    max: Option<Value>,
    currency: Text,
    period: Text,
}

impl From<Recruitee> for Raw {
    fn from(job: Recruitee) -> Self {
        let mut raw = Self {
            id: job.slug,
            title: job.title,
            company: text(job.company_name),
            is_remote: job.remote,
            contract: job.employment_type_code.into_iter().collect(),
            posted: day_of(job.published_at),
            closes: day_of(job.close_at),
            address: text(job.careers_url),
            parts: vec![
                (String::new(), text(job.description)),
                (String::new(), text(job.requirements)),
            ],
            ..Self::default()
        };
        if let Some(salary) = job.salary {
            raw.pay = Pay {
                amounts: [number(salary.min.as_ref()), number(salary.max.as_ref())],
                currency: text(salary.currency),
                unit: text(salary.period),
            };
        }
        for found in job.locations {
            raw.places
                .push(place([found.city, found.state, found.country]));
            raw.countries.extend(found.country_code);
        }
        raw
    }
}
