//! Measures the requirements against labels.
//! `cargo run --example measure_requirements -- <folder with jobs/ and labels/> [quiet]`
//!
//! The rules of the measure are in `fixtures/README.md`. With `quiet` it prints only totals, for the jobs that nobody
//! may read.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;
use std::{env, fs};

use lg_core::text::words;
use lg_jobs::requirement::{Weight, requirements};
use serde::Deserialize;

/// The smallest part in common of a mark and its label.
const SMALLEST_OVERLAP: f64 = 0.3;

#[derive(Deserialize)]
struct Label {
    job: String,
    requirements: Vec<Asked>,
}

#[derive(Deserialize)]
struct Asked {
    quote: String,
    kind: String,
    weight: String,
}

#[derive(Default)]
struct Totals {
    labels: usize,
    marks: usize,
    pairs: usize,
    kinds: usize,
    weights: usize,
}

#[expect(clippy::cast_precision_loss, reason = "the counts are small")]
fn part(some: usize, all: usize) -> f64 {
    some as f64 / all.max(1) as f64
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let folder = Path::new(arguments.first().ok_or("the folder is missing")?);
    let is_quiet = arguments.get(1).is_some_and(|word| word == "quiet");
    let mut paths: Vec<_> = fs::read_dir(folder.join("labels"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    let mut totals = Totals::default();
    for path in paths {
        let label: Label = serde_json::from_str(&fs::read_to_string(path)?)?;
        let posting = fs::read_to_string(folder.join("jobs").join(format!("{}.txt", label.job)))?;
        measure(&label, &posting, is_quiet, &mut totals)?;
    }
    println!(
        "labels {}, marks {}, found {:.1}%, correct {:.1}%, kind {:.1}%, weight {:.1}%",
        totals.labels,
        totals.marks,
        100.0 * part(totals.pairs, totals.labels),
        100.0 * part(totals.pairs, totals.marks),
        100.0 * part(totals.kinds, totals.pairs),
        100.0 * part(totals.weights, totals.pairs),
    );
    Ok(())
}

fn measure(
    label: &Label,
    posting: &str,
    is_quiet: bool,
    totals: &mut Totals,
) -> Result<(), Box<dyn Error>> {
    let all = words(posting);
    let inside = |start: usize, end: usize| -> BTreeSet<usize> {
        (0..all.len())
            .filter(|index| all[*index].place.start >= start && all[*index].place.end <= end)
            .collect()
    };
    let expected = label
        .requirements
        .iter()
        .map(|asked| {
            let start = posting
                .find(&asked.quote)
                .ok_or_else(|| format!("{} does not have a quote", label.job))?;
            Ok(inside(start, start + asked.quote.len()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let marks = requirements(posting);
    let marked: Vec<BTreeSet<usize>> = marks
        .iter()
        .map(|mark| inside(mark.place.start, mark.place.end))
        .collect();
    let mut overlaps = Vec::new();
    for (one, label_words) in expected.iter().enumerate() {
        for (other, mark_words) in marked.iter().enumerate() {
            let overlap = part(
                label_words.intersection(mark_words).count(),
                label_words.union(mark_words).count(),
            );
            if overlap >= SMALLEST_OVERLAP {
                overlaps.push((overlap, one, other));
            }
        }
    }
    overlaps.sort_by(|one, other| other.0.total_cmp(&one.0));
    let mut found = BTreeSet::new();
    let mut used = BTreeSet::new();
    for (_, one, other) in overlaps {
        if found.contains(&one) || used.contains(&other) {
            continue;
        }
        found.insert(one);
        used.insert(other);
        let (asked, mark) = (&label.requirements[one], &marks[other]);
        totals.kinds += usize::from((asked.kind == "condition") == mark.condition.is_some());
        totals.weights +=
            usize::from((asked.weight == "wanted") == (mark.weight == Weight::Wanted));
    }
    totals.labels += expected.len();
    totals.marks += marks.len();
    totals.pairs += found.len();
    if !is_quiet {
        println!(
            "== {}: labels {}, marks {}, pairs {}",
            label.job,
            expected.len(),
            marks.len(),
            found.len()
        );
        for (index, asked) in label.requirements.iter().enumerate() {
            if !found.contains(&index) {
                println!("  missed: {}", asked.quote);
            }
        }
        for (index, mark) in marks.iter().enumerate() {
            if !used.contains(&index) {
                println!("  wrong:  {}", &posting[mark.place.clone()]);
            }
        }
    }
    Ok(())
}
