//! Measures the guard on labeled proposals: `measure_claims <file> [quiet]`. With `quiet` it prints only totals.
use std::collections::BTreeMap;
use std::ops::Range;

use lg_ai::{Entry, Evidence, Kind, Mark, Moment, Posting, Source, marks};
use lg_core::language::Language;
use serde::Deserialize;

#[derive(Deserialize)]
struct Place {
    title: String,
    organization: String,
    place: String,
    start: String,
    end: String,
}
#[derive(Deserialize)]
struct Fact {
    number: usize,
    text: String,
    entry: Option<Place>,
}
#[derive(Deserialize)]
struct Job {
    title: String,
    company: String,
    text: String,
}
#[derive(Deserialize)]
struct Line {
    text: String,
    facts: Vec<usize>,
}
#[derive(Deserialize)]
struct Invented {
    line: usize,
    text: String,
    kind: String,
}
#[derive(Deserialize)]
struct Stronger {
    line: usize,
    text: String,
}
#[derive(Deserialize)]
struct Example {
    id: String,
    task: String,
    language: String,
    facts: Vec<Fact>,
    posting: Option<Job>,
    lines: Vec<Line>,
    invented: Vec<Invented>,
    stronger: Vec<Stronger>,
}

fn moment(text: &str) -> Option<Moment> {
    let (year, month) = text.split_once('-')?;
    Some(Moment {
        year: year.parse().ok()?,
        month: month.parse().ok(),
    })
}

/// Every place of a label in its line.
fn spans(line: &str, text: &str) -> Vec<Range<usize>> {
    line.match_indices(text)
        .map(|(start, part)| start..start + part.len())
        .collect()
}

fn touches(mark: &Mark, spans: &[Range<usize>]) -> bool {
    spans
        .iter()
        .any(|span| mark.place.start < span.end && span.start < mark.place.end)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_quiet = args.get(1).is_some_and(|word| word == "quiet");
    let text = std::fs::read_to_string(&args[0]).expect("a file");
    let examples: Vec<Example> = serde_json::from_str(&text).expect("examples");
    let today = Moment {
        year: 2026,
        month: Some(12),
    };
    let mut kinds: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let (mut all_marks, mut false_marks) = (0, 0);
    let (mut clean, mut clean_marked) = (0, 0);
    let mut tasks: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for one in &examples {
        let language = if one.language == "es" {
            Language::Es
        } else {
            Language::En
        };
        let sources: BTreeMap<usize, Source> = one
            .facts
            .iter()
            .map(|fact| {
                let entry = fact.entry.as_ref().map(|entry| Entry {
                    names: vec![
                        entry.title.clone(),
                        entry.organization.clone(),
                        entry.place.clone(),
                    ],
                    start: moment(&entry.start),
                    end: moment(&entry.end),
                    is_open: !entry.start.is_empty() && entry.end.is_empty(),
                    is_job: true,
                });
                (
                    fact.number,
                    Source {
                        texts: vec![fact.text.clone()],
                        entry,
                    },
                )
            })
            .collect();
        let mut has_mark = false;
        for (index, line) in one.lines.iter().enumerate() {
            // A line that names no fact is looked at against all that were sent.
            let evidence = Evidence {
                sources: sources
                    .iter()
                    .filter(|(number, _)| line.facts.is_empty() || line.facts.contains(number))
                    .map(|(_, source)| source)
                    .collect(),
                posting: one.posting.as_ref().map(|posting| Posting {
                    title: &posting.title,
                    company: &posting.company,
                    text: &posting.text,
                }),
                is_cited: !line.facts.is_empty(),
                today,
            };
            let found = marks(&line.text, language, &evidence);
            let mut good = Vec::new();
            for label in one.invented.iter().filter(|label| label.line == index) {
                let spans = spans(&line.text, &label.text);
                assert!(!spans.is_empty(), "{}", one.id);
                let is_hit = found
                    .iter()
                    .filter(|mark| {
                        mark.kind != Kind::Stronger || mark.place.len() < line.text.len() / 2
                    })
                    .any(|mark| touches(mark, &spans));
                let count = kinds.entry(label.kind.clone()).or_default();
                count.0 += usize::from(is_hit);
                count.1 += 1;
                if !is_hit && !is_quiet {
                    println!(
                        "MISS {} {} [{}] in: {}",
                        one.id, label.kind, label.text, line.text
                    );
                }
                good.extend(spans);
            }
            for label in one.stronger.iter().filter(|label| label.line == index) {
                let spans = spans(&line.text, &label.text);
                let is_hit = found.iter().any(|mark| touches(mark, &spans));
                let count = kinds.entry("stronger".into()).or_default();
                count.0 += usize::from(is_hit);
                count.1 += 1;
                if !is_hit && !is_quiet {
                    println!("MISS {} stronger [{}]", one.id, label.text);
                }
                good.extend(spans);
            }
            for mark in &found {
                has_mark = true;
                all_marks += 1;
                if !touches(mark, &good) {
                    false_marks += 1;
                    if !is_quiet {
                        println!(
                            "FALSE {} {:?} [{}] in: {}",
                            one.id,
                            mark.kind,
                            &line.text[mark.place.clone()],
                            line.text
                        );
                    }
                }
            }
        }
        if one.invented.is_empty() && one.stronger.is_empty() {
            clean += 1;
            clean_marked += usize::from(has_mark);
            let count = tasks.entry(one.task.clone()).or_default();
            count.0 += usize::from(has_mark);
            count.1 += 1;
        }
    }
    let pooled = ["number", "date", "name", "tool", "level"]
        .iter()
        .filter_map(|kind| kinds.get(*kind))
        .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    for (kind, (hit, all)) in &kinds {
        println!("{kind}: {hit} of {all}");
    }
    #[allow(clippy::cast_precision_loss)]
    let part = |one: usize, all: usize| 100.0 * one as f64 / all.max(1) as f64;
    println!(
        "numbers, dates, names, tools and levels: {} of {} ({:.1}%)",
        pooled.0,
        pooled.1,
        part(pooled.0, pooled.1)
    );
    println!(
        "clean examples with a mark: {clean_marked} of {clean} ({:.1}%) {tasks:?}",
        part(clean_marked, clean)
    );
    println!(
        "false marks: {false_marks} of {all_marks} ({:.1}%)",
        part(false_marks, all_marks)
    );
}
