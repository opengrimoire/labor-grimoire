//! The answer of Personio, which is XML.

use quick_xml::Reader;
use quick_xml::events::Event;

use super::{Answer, Raw, Unreadable};
use crate::data::day;

/// Marks inside marks. The answer has five.
const DEPTH: usize = 20;

/// The signs that XML writes with a name.
fn named(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

/// Puts the text of one mark, which is inside these others, in the job.
fn put(raw: &mut Raw, path: &[String], text: String) {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    match path.as_slice() {
        ["id"] => raw.id = text,
        ["name"] => raw.title = text,
        ["subcompany"] => raw.company = text,
        ["office"] | ["additionalOffices", "office"] => raw.places.push(text),
        ["employmentType" | "schedule"] => raw.contract.push(text),
        ["createdAt"] => raw.posted = day(&text),
        ["salaryInformation", "min"] => raw.pay.amounts[0] = text.parse().ok(),
        ["salaryInformation", "max"] => raw.pay.amounts[1] = text.parse().ok(),
        ["salaryInformation", "currencyCode"] => raw.pay.currency = text,
        ["salaryInformation", "type"] => raw.pay.unit = text,
        ["jobDescriptions", "jobDescription", "name"] => raw.parts.push((text, String::new())),
        ["jobDescriptions", "jobDescription", "value"] => match raw.parts.last_mut() {
            Some((_, value)) if value.is_empty() => *value = text,
            _ => raw.parts.push((String::new(), text)),
        },
        _ => {}
    }
}

/// Reads the list, which also has the whole text of each job.
pub(super) fn read(bytes: &[u8]) -> Result<Answer, Unreadable> {
    let text = std::str::from_utf8(bytes).map_err(|_| Unreadable)?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().expand_empty_elements = true;
    let mut answer = Answer::default();
    let mut path: Vec<String> = Vec::new();
    let mut raw = Raw::default();
    let mut current = String::new();
    let mut is_list = false;
    loop {
        match reader.read_event().map_err(|_| Unreadable)? {
            // A list that is cut would look as if the other jobs had closed.
            Event::Eof if !path.is_empty() || !is_list => return Err(Unreadable),
            Event::Eof => return Ok(answer),
            Event::Start(tag) => {
                let name = tag.local_name().as_ref().to_owned();
                if path.is_empty() && name != "workzag-jobs" || path.len() >= DEPTH {
                    return Err(Unreadable);
                }
                is_list = true;
                path.push(name);
                if path.len() == 2 {
                    raw = Raw::default();
                }
                current.clear();
            }
            Event::End(_) => {
                match path.get(1).map(String::as_str) {
                    Some("position") if path.len() > 2 => {
                        put(&mut raw, &path[2..], std::mem::take(&mut current));
                    }
                    Some("position") => {
                        answer.jobs.push(std::mem::take(&mut raw));
                    }
                    _ => {}
                }
                current.clear();
                path.pop();
            }
            Event::Text(piece) => current.push_str(&piece.xml10_content()),
            Event::CData(piece) => current.push_str(&piece.xml10_content()),
            Event::GeneralRef(name) => current.extend(
                name.resolve_char_ref()
                    .ok()
                    .flatten()
                    .or_else(|| named(&name.xml10_content())),
            ),
            _ => {}
        }
    }
}
