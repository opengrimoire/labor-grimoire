//! Measures the selection against labels.
//! `cargo run --example measure_selection -- <folder with jobs/ and labels/> <folder with people/> [marked] [quiet]`
//!
//! With `marked` it uses the labeled requirements, as if the person had marked them in the posting. With `quiet` it
//! prints only totals, for the jobs that nobody may read.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;
use std::{env, fs};

use lg_core::date::PartialDate;
use lg_core::profile::{End, Entry, Profile};
use lg_jobs::job::named;
use lg_jobs::plan::Plan;
use lg_jobs::requirement::{Condition, Requirement, Weight, requirements};
use lg_match::cover::{Answer, cover};
use lg_match::select::{Limits, rank};
use serde::Deserialize;

/// The labels were written in this year.
const TODAY: PartialDate = PartialDate::Year(2026);

#[derive(Deserialize)]
struct Label {
    job: String,
    person: String,
    requirements: Vec<Asked>,
    facts: Facts,
}

#[derive(Deserialize)]
struct Asked {
    quote: String,
    kind: String,
    weight: String,
    state: String,
}

#[derive(Deserialize)]
struct Facts {
    must: Vec<String>,
    /// Facts that do not belong in a CV for this job.
    not: Vec<String>,
}

#[derive(Default)]
struct Totals {
    must: usize,
    chosen: usize,
    baseline: usize,
    /// Facts that do not belong in the CV, those of them that are there, and those that the baseline has.
    not: usize,
    not_chosen: usize,
    not_baseline: usize,
    states: usize,
    right_states: usize,
    /// Requirements that the app calls shown, and those of them that the label calls shown too.
    claimed: usize,
    right_claims: usize,
}

#[expect(clippy::cast_precision_loss, reason = "the counts are small")]
fn percent(some: usize, all: usize) -> f64 {
    100.0 * some as f64 / all.max(1) as f64
}

/// The newest entries first, and the rest in the order of the profile, without reading the job.
fn baseline(profile: &Profile, limits: Limits) -> BTreeSet<String> {
    let key = |entry: &Entry| {
        let end = match entry.end {
            End::Current => "9999".to_owned(),
            End::On(date) => date.to_string(),
            End::Unknown => entry
                .start
                .map_or_else(|| "0000".to_owned(), |date| date.to_string()),
        };
        let start = entry.start.map(|date| date.to_string()).unwrap_or_default();
        (end, start)
    };
    let mut entries: Vec<&Entry> = profile.entries.iter().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(key(entry)));
    let of_entries = entries
        .iter()
        .flat_map(|entry| &entry.facts)
        .take(limits.of_entries);
    let of_person = profile.facts.iter().take(limits.of_person);
    of_entries
        .chain(of_person)
        .map(|fact| fact.id.clone())
        .collect()
}

fn marked(label: &Label, posting: &str) -> Result<Vec<Requirement>, String> {
    label
        .requirements
        .iter()
        .map(|asked| {
            let start = posting
                .find(&asked.quote)
                .ok_or_else(|| format!("{} does not have a quote", label.job))?;
            let place = start..start + asked.quote.len();
            // The kind of a mark comes from the same rules that read a whole posting.
            let condition = requirements(&format!("Requirements\n- {}", asked.quote))
                .into_iter()
                .find_map(|found| found.condition)
                .or((asked.kind == "condition").then_some(Condition::Years));
            let weight = if asked.weight == "wanted" {
                Weight::Wanted
            } else {
                Weight::Required
            };
            Ok(Requirement {
                place,
                condition,
                weight,
            })
        })
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let folder = Path::new(arguments.first().ok_or("the folder of jobs is missing")?);
    let people = Path::new(arguments.get(1).ok_or("the folder of people is missing")?);
    let has = |word: &str| arguments.iter().skip(2).any(|argument| argument == word);
    let (is_marked, is_quiet) = (has("marked"), has("quiet"));
    let limits = Limits::default();
    let mut paths: Vec<_> = fs::read_dir(folder.join("labels"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    let mut totals = Totals::default();
    for path in paths {
        let label: Label = serde_json::from_str(&fs::read_to_string(path)?)?;
        let posting = fs::read_to_string(folder.join("jobs").join(format!("{}.txt", label.job)))?;
        let person = people.join(format!("{}.json", label.person));
        let profile: Profile = serde_json::from_str(&fs::read_to_string(person)?)?;
        let by_person = named(marked(&label, &posting)?);
        let asked = if is_marked {
            by_person.clone()
        } else {
            named(requirements(&posting))
        };
        let ranking = rank(
            &profile.confirmed(),
            &posting,
            &asked,
            &Plan::default(),
            limits,
            TODAY,
        );
        let chosen = ranking.best(limits.of_entries).facts;
        let chosen: BTreeSet<String> = chosen.into_iter().map(|choice| choice.id).collect();
        let must: BTreeSet<String> = label.facts.must.iter().cloned().collect();
        let found = must.intersection(&chosen).count();
        let simple = baseline(&profile, limits);
        let base = must.intersection(&simple).count();
        let not: BTreeSet<String> = label.facts.not.iter().cloned().collect();
        let not_found: Vec<&String> = not.intersection(&chosen).collect();
        totals.not += not.len();
        totals.not_chosen += not_found.len();
        totals.not_baseline += not.intersection(&simple).count();
        totals.must += must.len();
        totals.chosen += found;
        totals.baseline += base;
        let answers = cover(&profile.confirmed(), &posting, &by_person);
        for (asked, coverage) in label.requirements.iter().zip(&answers) {
            let answer = match coverage.answer {
                Answer::Shown => "shown",
                Answer::Unclear => "unclear",
                Answer::Missing => "missing",
            };
            totals.states += 1;
            totals.right_states += usize::from(answer == asked.state);
            totals.claimed += usize::from(answer == "shown");
            totals.right_claims += usize::from(answer == "shown" && asked.state == "shown");
            if !is_quiet && answer != asked.state {
                println!(
                    "  {} -> {answer} {:?}: {}",
                    asked.state, coverage.facts, asked.quote
                );
            }
        }
        if !is_quiet {
            let missed: Vec<&String> = must.difference(&chosen).collect();
            println!(
                "== {}: must {}, chosen {found}, baseline {base}, missed {missed:?}, too many {not_found:?}",
                label.job,
                must.len()
            );
        }
    }
    println!(
        "must {}, chosen {:.1}%, baseline {:.1}%, not {}, chosen {:.1}%, baseline {:.1}%, states {} right {:.1}%, shown {} right {:.1}%",
        totals.must,
        percent(totals.chosen, totals.must),
        percent(totals.baseline, totals.must),
        totals.not,
        percent(totals.not_chosen, totals.not),
        percent(totals.not_baseline, totals.not),
        totals.states,
        percent(totals.right_states, totals.states),
        totals.claimed,
        percent(totals.right_claims, totals.claimed),
    );
    Ok(())
}
