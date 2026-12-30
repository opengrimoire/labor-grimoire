//! Measures the warning signs against labeled passages.
//! `cargo run --example measure_warnings -- <file> [quiet]`
//!
//! The file is a list of `{"text", "language", "signs", "mexico"}`, where `mexico` is true, false, or null when the
//! passage does not say it. With `quiet` it prints only totals, for the passages that nobody may read.

use std::collections::BTreeMap;
use std::error::Error;
use std::{env, fs};

use jiff::civil::Date;
use lg_jobs::job::Job;
use lg_jobs::warning::{Region, Sign, region, warnings};
use serde::Deserialize;

#[derive(Deserialize)]
struct Passage {
    text: String,
    signs: Vec<Sign>,
    mexico: Option<bool>,
}

#[derive(Default)]
struct Totals {
    labels: usize,
    right: usize,
    wrong: usize,
}

#[derive(Default)]
struct Regions {
    expected: usize,
    found: usize,
    wrong: usize,
    unsaid: usize,
}

#[expect(clippy::cast_precision_loss, reason = "the counts are small")]
fn percent(some: usize, all: usize) -> f64 {
    100.0 * some as f64 / all.max(1) as f64
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let file = arguments.first().ok_or("the file is missing")?;
    let is_quiet = arguments.get(1).is_some_and(|word| word == "quiet");
    let passages: Vec<Passage> = serde_json::from_str(&fs::read_to_string(file)?)?;
    let today = Date::constant(2026, 1, 1);
    let mut signs: BTreeMap<Sign, Totals> = BTreeMap::new();
    let mut regions = Regions::default();
    let (mut clean, mut false_alarms) = (0, 0);
    for (index, passage) in passages.iter().enumerate() {
        let found = warnings(&passage.text);
        let mut notes = Vec::new();
        for sign in &passage.signs {
            let is_found = found.iter().any(|one| one.sign == *sign);
            let totals = signs.entry(*sign).or_default();
            totals.labels += 1;
            totals.right += usize::from(is_found);
            if !is_found {
                notes.push(format!("missed {sign:?}"));
            }
        }
        for one in &found {
            if !passage.signs.contains(&one.sign) {
                signs.entry(one.sign).or_default().wrong += 1;
                notes.push(format!(
                    "wrong {:?}: {}",
                    one.sign,
                    &passage.text[one.place.clone()]
                ));
            }
        }
        if passage.signs.is_empty() {
            clean += 1;
            false_alarms += usize::from(!found.is_empty());
        }
        let is_mexico =
            region(&Job::read(&passage.text, today).about, &passage.text) == Some(Region::Mexico);
        regions.expected += usize::from(passage.mexico == Some(true));
        match (passage.mexico, is_mexico) {
            (Some(true), true) => regions.found += 1,
            (Some(true), false) => notes.push("missed Mexico".to_owned()),
            (Some(false), true) => {
                regions.wrong += 1;
                notes.push("wrong Mexico".to_owned());
            }
            (None, true) => {
                regions.unsaid += 1;
                notes.push("Mexico, not labeled".to_owned());
            }
            (_, false) => {}
        }
        if !is_quiet && !notes.is_empty() {
            println!("{index}: {}\n    {}", notes.join(", "), passage.text);
        }
    }
    let mut all = Totals::default();
    for (sign, totals) in &signs {
        println!(
            "{sign:?}: labels {}, found {}, wrong {}",
            totals.labels, totals.right, totals.wrong
        );
        all.labels += totals.labels;
        all.right += totals.right;
        all.wrong += totals.wrong;
    }
    println!(
        "labels {}, found {:.1}%, correct {:.1}%, false alarms {false_alarms} of {clean}",
        all.labels,
        percent(all.right, all.labels),
        percent(all.right, all.right + all.wrong),
    );
    println!(
        "mexico {}, found {}, wrong {}, not labeled {}",
        regions.expected, regions.found, regions.wrong, regions.unsaid
    );
    Ok(())
}
