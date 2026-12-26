//! The data that a page has for search engines, in the format `JobPosting` of schema.org.
//!
//! The extension reads the same data in the browser, in `posting.ts`. Both follow `fixtures/boundary/job-data.json`.

use std::collections::BTreeSet;

use jiff::civil::Date;
use lg_core::country;
use lg_core::language::Language;
use serde_json::{Map, Value};

use crate::Posting;
use crate::words::{contract, join, remote, salary, short};

/// Limits of the data. A page can say anything there.
const LONGEST_SCRIPT: usize = 500_000;
const MOST_THINGS: usize = 1_000;

type Thing = Map<String, Value>;

/// One value or a list of them, as the format allows for every field.
fn list(value: Option<&Value>) -> &[Value] {
    match value {
        None | Some(Value::Null) => &[],
        Some(Value::Array(list)) => list,
        Some(one) => std::slice::from_ref(one),
    }
}

/// A name that is a text, or the field `name` of a thing.
fn name(value: Option<&Value>) -> String {
    let value = match value {
        Some(Value::Object(thing)) => thing.get("name"),
        other => other,
    };
    short(value.and_then(Value::as_str).unwrap_or_default())
}

fn country_name(value: Option<&Value>, language: Language) -> String {
    let text = name(value);
    country::name(&text, language).map_or(text, str::to_owned)
}

fn place(thing: &Thing, language: Language) -> String {
    let places = list(thing.get("jobLocation")).iter().map(|place| {
        let address = place.get("address").unwrap_or(place);
        let Value::Object(address) = address else {
            return name(Some(address));
        };
        let parts = [
            name(address.get("addressLocality")),
            name(address.get("addressRegion")),
            country_name(address.get("addressCountry"), language),
        ];
        join(parts, ", ")
    });
    let is_remote = list(thing.get("jobLocationType"))
        .iter()
        .any(|kind| kind == "TELECOMMUTE");
    if !is_remote {
        return join(places, "; ");
    }
    let limits = list(thing.get("applicantLocationRequirements"))
        .iter()
        .map(|place| country_name(Some(place), language));
    join(
        std::iter::once(remote(language).to_owned())
            .chain(places)
            .chain(limits),
        "; ",
    )
}

/// An amount that is a number or a text with only a number.
pub(crate) fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn pay(value: Option<&Value>, language: Language) -> String {
    let Some(value) = list(value).first() else {
        return String::new();
    };
    let Value::Object(whole) = value else {
        return name(Some(value));
    };
    let range = whole
        .get("value")
        .and_then(Value::as_object)
        .unwrap_or(whole);
    let limits = [number(range.get("minValue")), number(range.get("maxValue"))];
    let amounts = if limits.iter().flatten().any(|amount| *amount > 0.0) {
        limits
    } else {
        let exact = number(range.get("value"));
        [exact, exact]
    };
    let unit = range.get("unitText").or_else(|| whole.get("unitText"));
    salary(amounts, &name(whole.get("currency")), &name(unit), language)
}

/// The day of a date with or without its time.
pub(crate) fn day(text: &str) -> Option<Date> {
    let text = text.trim();
    let (day, rest) = text.split_at_checked(10)?;
    (rest.is_empty() || rest.starts_with(['T', ' '])).then(|| day.parse().ok())?
}

fn is_job(thing: &Thing) -> bool {
    list(thing.get("@type"))
        .iter()
        .any(|kind| kind == "JobPosting" || kind == "https://schema.org/JobPosting")
}

/// The only job of the data, which can be one thing, a list or a graph of things. A page with several jobs is a list,
/// and has none.
fn only_job(scripts: &[String]) -> Option<Thing> {
    let mut waiting: Vec<Value> = scripts
        .iter()
        .filter(|script| script.len() <= LONGEST_SCRIPT)
        // Damaged data of a page is like no data: the text of the page is there.
        .filter_map(|script| serde_json::from_str(script).ok())
        .collect();
    let mut found = BTreeSet::new();
    let mut job = None;
    for _ in 0..MOST_THINGS {
        match waiting.pop() {
            None => break,
            Some(Value::Array(list)) => waiting.extend(list.into_iter().take(MOST_THINGS)),
            Some(Value::Object(mut thing)) => {
                waiting.extend(thing.remove("@graph"));
                if is_job(&thing) {
                    found.insert(Value::Object(thing.clone()).to_string());
                    job = Some(thing);
                }
            }
            Some(_) => {}
        }
    }
    job.filter(|_| found.len() == 1)
}

/// Reads the job that a page describes in its data. The text is HTML, as the page has it.
pub(crate) fn read(scripts: &[String], language: Language) -> Option<Posting> {
    let thing = only_job(scripts)?;
    let kinds: Vec<&str> = list(thing.get("employmentType"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let text = |field: &str| thing.get(field).and_then(Value::as_str).unwrap_or_default();
    Some(Posting {
        title: short(text("title")),
        company: name(list(thing.get("hiringOrganization")).first()),
        place: place(&thing, language),
        salary: pay(thing.get("baseSalary"), language),
        contract: contract(&kinds, language),
        posted: day(text("datePosted")),
        text: text("description").to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_one(script: &str) -> Option<Posting> {
        read(&[script.to_owned()], Language::Es)
    }

    #[test]
    fn the_app_reads_the_same_as_the_extension() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../../fixtures/boundary/job-data.json"))
                .expect("the cases");
        for case in cases {
            let scripts: Vec<String> = list(case.get("scripts"))
                .iter()
                .map(Value::to_string)
                .collect();
            let language = match case["language"].as_str() {
                Some("es") => Language::Es,
                _ => Language::En,
            };
            let found = read(&scripts, language).map(|posting| {
                serde_json::json!({
                    "title": posting.title,
                    "company": posting.company,
                    "place": posting.place,
                    "salary": posting.salary,
                    "contract": posting.contract,
                    "posted": posting.posted.map_or_else(String::new, |day| day.to_string()),
                    "text": posting.text,
                })
            });
            assert_eq!(
                found.unwrap_or_default(),
                case["posting"],
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn data_of_another_shape_is_unknown() {
        for script in [
            "",
            "{",
            "[]",
            "null",
            "\"JobPosting\"",
            r#"{"@type":"Product"}"#,
        ] {
            assert!(read_one(script).is_none(), "{script}");
        }
        let strange = read_one(
            r#"{"@type":"JobPosting","title":7,"hiringOrganization":[[]],"jobLocation":[3,{"address":[]}],
            "baseSalary":[{"value":{"minValue":{}}}],"employmentType":{},"datePosted":"2026-02-30","description":[]}"#,
        );
        assert_eq!(strange, Some(Posting::default()));
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        assert!(read_one(&deep).is_none());
    }
}
