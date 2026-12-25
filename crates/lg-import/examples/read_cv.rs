//! Prints the draft of a CV file as JSON, to compare it with what a person reads in it.
//!
//! `cargo run -p lg-import --example read_cv -- <file>`

use std::process::ExitCode;

use lg_import::draft::{Item, Place, draft};
use lg_import::incoming::incoming;
use lg_import::sheet::Line;
use serde_json::json;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: read_cv <file>");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let sheet = match lg_import::read(&bytes) {
        Ok(sheet) => sheet,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let draft = draft(&sheet);
    let texts = |items: &[Item]| {
        items
            .iter()
            .map(|item| item.text.replace('\t', " "))
            .collect::<Vec<_>>()
    };
    let entries: Vec<_> = draft
        .entries
        .iter()
        .map(|entry| {
            json!({
                "kind": entry.kind,
                "organization": entry.organization,
                "role": entry.role,
                "start": entry.start.map(|date| date.to_string()),
                "end": Option::<String>::from(entry.end),
                "facts": texts(&entry.facts),
            })
        })
        .collect();
    let unplaced: Vec<String> = sheet
        .lines
        .iter()
        .zip(&draft.places)
        .filter(|(_, place)| **place == Place::Nowhere)
        .map(|(line, _)| line.text())
        .collect();
    let titles: Vec<usize> = (0..draft.places.len())
        .filter(|line| matches!(draft.places[*line], Place::Title | Place::Furniture))
        .collect();
    let result = json!({
        "entries": entries,
        "skills": texts(&draft.skills),
        "languages": texts(&draft.languages),
        "certificates": texts(&draft.certificates),
        "contact": { "name": draft.name, "email": draft.email, "phone": draft.phone, "place": draft.place },
        "unplaced": unplaced,
        "incoming": incoming(&sheet),
        "titles": titles,
        "lines": sheet.lines.iter().map(Line::text).collect::<Vec<_>>(),
    });
    println!("{result}");
    ExitCode::SUCCESS
}
