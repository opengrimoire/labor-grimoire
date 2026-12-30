//! Measures the fields of a posting against labels.
//! `cargo run --example measure_header -- <folder with jobs/ and labels/> [quiet]`
//!
//! A field is right, empty when its label has a text, or wrong. A text is right when it says the same as its label, or
//! when one contains the other and the shorter one has at least half of the words. With `quiet` it prints only totals,
//! for the jobs that nobody may read.

use std::error::Error;
use std::path::Path;
use std::{env, fs};

use jiff::civil::date;
use lg_core::language::Language;
use lg_core::text::words;
use lg_jobs::header::header;
use serde::Deserialize;

const FIELDS: [&str; 5] = ["title", "company", "place", "salary", "contract"];

#[derive(Deserialize)]
struct Label {
    job: String,
    posting: Posting,
}

#[derive(Deserialize)]
struct Posting {
    title: Option<String>,
    company: Option<String>,
    place: Option<String>,
    salary: Option<String>,
    contract: Option<String>,
    language: Language,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    labels: usize,
    right: usize,
    empty: usize,
    wrong: usize,
}

fn is_right(expected: &str, found: &str) -> bool {
    let plain =
        |text: &str| -> Vec<String> { words(text).into_iter().map(|word| word.plain).collect() };
    let (one, other) = (plain(expected), plain(found));
    let (short, long) = if one.len() < other.len() {
        (one, other)
    } else {
        (other, one)
    };
    !short.is_empty()
        && short.len() * 2 >= long.len()
        && long.windows(short.len()).any(|part| part == short)
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let folder = Path::new(arguments.first().ok_or("the folder is missing")?);
    let is_quiet = arguments.get(1).is_some_and(|word| word == "quiet");
    let mut paths: Vec<_> = fs::read_dir(folder.join("labels"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    let mut totals = [Totals::default(); FIELDS.len()];
    let (mut languages, mut postings) = (0, 0);
    for path in paths {
        let label: Label = serde_json::from_str(&fs::read_to_string(path)?)?;
        let posting = fs::read_to_string(folder.join("jobs").join(format!("{}.txt", label.job)))?;
        let found = header(&posting, date(2026, 1, 15));
        let asked = label.posting;
        postings += 1;
        languages += usize::from(found.language == asked.language);
        let pairs = [
            (asked.title, found.title),
            (asked.company, found.company),
            (asked.place, found.place),
            (asked.salary, found.salary),
            (asked.contract, found.contract),
        ];
        for ((name, total), (expected, found)) in FIELDS.iter().zip(&mut totals).zip(pairs) {
            total.labels += usize::from(expected.is_some());
            let is_wrong = match (&expected, &found) {
                (_, None) => {
                    total.empty += usize::from(expected.is_some());
                    false
                }
                (Some(expected), Some(found)) if is_right(expected, found) => {
                    total.right += 1;
                    false
                }
                _ => true,
            };
            total.wrong += usize::from(is_wrong);
            if !is_quiet && (is_wrong || (expected.is_some() && found.is_none())) {
                println!("{} {name}: {found:?} instead of {expected:?}", label.job);
            }
        }
    }
    let mut all = Totals::default();
    for (name, total) in FIELDS.iter().zip(totals) {
        println!(
            "{name}: labels {}, right {}, empty {}, wrong {}",
            total.labels, total.right, total.empty, total.wrong
        );
        all.labels += total.labels;
        all.right += total.right;
        all.empty += total.empty;
        all.wrong += total.wrong;
    }
    println!(
        "all: labels {}, right {}, empty {}, wrong {} of {} fields, language {languages} of {postings}",
        all.labels,
        all.right,
        all.empty,
        all.wrong,
        postings * FIELDS.len()
    );
    Ok(())
}
