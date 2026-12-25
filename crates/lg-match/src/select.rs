//! The facts for one page: those that answer the most of the job, with less value for a second answer to the same
//! requirement.

use std::collections::BTreeSet;

use lg_core::date::PartialDate;
use lg_core::profile::{Confirmed, End, Entry, Id};
use lg_jobs::requirement::{Requirement, Weight};
use serde::{Deserialize, Serialize};

use crate::cover::{Asked, Comparison, Known};
use crate::terms::Terms;

/// How much a requirement counts.
const REQUIRED: f64 = 1.0;
const WANTED: f64 = 0.6;
/// From this fit on, a requirement is a reason to choose a fact.
const FEWEST_FIT: f64 = 0.25;
/// What a fact is worth apart from the requirements. Each number is small next to one whole requirement.
const CLOSE_TO_THE_JOB: f64 = 0.8;
const STARRED: f64 = 0.15;
const HAS_NUMBER: f64 = 0.05;
const RECENT: f64 = 0.15;
/// After these years, a job is no longer recent.
const YEARS_OF_RECENT: f64 = 10.0;

/// How many facts fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Facts of jobs, studies and other entries.
    pub of_entries: usize,
    /// Skills, languages, certificates and licenses.
    pub of_person: usize,
}

impl Default for Limits {
    /// One page.
    fn default() -> Self {
        Self {
            of_entries: 14,
            of_person: 12,
        }
    }
}

/// What the person decided about some facts. It wins over the selection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wishes {
    /// These are always chosen.
    pub keep: BTreeSet<Id>,
    /// These are never chosen.
    pub leave_out: BTreeSet<Id>,
}

/// Why a fact is in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Reason {
    /// The person keeps it.
    Kept,
    /// It answers a requirement.
    Answers {
        /// Its place in the list of requirements.
        requirement: usize,
    },
    /// The person marked it as important.
    Starred,
    /// It has a number.
    HasNumber,
    /// There was space for it.
    Space,
}

/// A chosen fact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// Name of the fact.
    pub fact: Id,
    /// Why it is here, the strongest reason first.
    pub reasons: Vec<Reason>,
}

/// Returns the facts for a document, the most useful first.
///
/// The same input always gives the same result. `today` says which jobs are recent.
#[must_use]
pub fn select(
    profile: &Confirmed,
    posting: &str,
    requirements: &[Requirement],
    wishes: &Wishes,
    limits: Limits,
    today: PartialDate,
) -> Vec<Choice> {
    let comparison = Comparison::of(profile);
    let asked: Vec<(f64, Asked)> = requirements
        .iter()
        .map(|requirement| {
            let weight = match requirement.weight {
                Weight::Required => REQUIRED,
                Weight::Wanted => WANTED,
            };
            (weight, Asked::of(posting, requirement))
        })
        .collect();
    let mut whole = Terms::default();
    for requirement in requirements {
        whole.add(Terms::of(requirement.words(posting)));
    }
    if whole.is_empty() {
        whole = Terms::of(posting);
    }
    let candidates: Vec<Candidate<'_, '_>> = comparison
        .known
        .iter()
        .filter(|known| !wishes.leave_out.contains(&known.fact.id))
        .map(|known| Candidate {
            known,
            fits: asked
                .iter()
                .map(|(_, asked)| comparison.fit(known, asked))
                .collect(),
            alone: CLOSE_TO_THE_JOB * comparison.closeness(known, &whole)
                + value_alone(known, today),
            is_kept: wishes.keep.contains(&known.fact.id),
        })
        .collect();
    let weights: Vec<f64> = asked.iter().map(|(weight, _)| *weight).collect();
    let (of_entries, of_person): (Vec<_>, Vec<_>) = candidates
        .into_iter()
        .partition(|candidate| candidate.known.entry.is_some());
    let mut open = vec![1.0; weights.len()];
    let mut chosen = choose(of_entries, limits.of_entries, &weights, &mut open);
    chosen.extend(choose(of_person, limits.of_person, &weights, &mut open));
    chosen
}

struct Candidate<'a, 'b> {
    known: &'b Known<'a>,
    /// How well it answers each requirement.
    fits: Vec<f64>,
    /// What it is worth without them.
    alone: f64,
    is_kept: bool,
}

/// Takes the best fact again and again. `open` is the part of each requirement that no chosen fact answers.
fn choose(
    mut candidates: Vec<Candidate<'_, '_>>,
    limit: usize,
    weights: &[f64],
    open: &mut [f64],
) -> Vec<Choice> {
    let mut chosen = Vec::new();
    while !candidates.is_empty() {
        let value = |candidate: &Candidate<'_, '_>| {
            let answers: f64 = candidate
                .fits
                .iter()
                .zip(weights)
                .zip(&*open)
                .map(|((fit, weight), open)| fit * weight * open)
                .sum();
            (candidate.is_kept, answers + candidate.alone)
        };
        let mut best = 0;
        for index in 1..candidates.len() {
            let (one, other) = (value(&candidates[index]), value(&candidates[best]));
            // Only a better fact wins, so equal facts keep the order of the person.
            if one.0.cmp(&other.0).then(one.1.total_cmp(&other.1)).is_gt() {
                best = index;
            }
        }
        if chosen.len() >= limit && !candidates[best].is_kept {
            break;
        }
        let candidate = candidates.remove(best);
        chosen.push(Choice {
            fact: candidate.known.fact.id.clone(),
            reasons: reasons(&candidate),
        });
        for (open, fit) in open.iter_mut().zip(&candidate.fits) {
            *open *= 1.0 - fit;
        }
    }
    chosen
}

fn reasons(candidate: &Candidate<'_, '_>) -> Vec<Reason> {
    let mut answers: Vec<(usize, f64)> = candidate
        .fits
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, fit)| *fit >= FEWEST_FIT)
        .collect();
    answers.sort_by(|one, other| other.1.total_cmp(&one.1));
    let mut found: Vec<Reason> = candidate
        .is_kept
        .then_some(Reason::Kept)
        .into_iter()
        .collect();
    found.extend(
        answers
            .into_iter()
            .map(|(requirement, _)| Reason::Answers { requirement }),
    );
    if candidate.known.fact.starred {
        found.push(Reason::Starred);
    }
    if has_number(candidate.known) {
        found.push(Reason::HasNumber);
    }
    if found.is_empty() {
        found.push(Reason::Space);
    }
    found
}

fn has_number(known: &Known<'_>) -> bool {
    known
        .fact
        .words
        .iter()
        .any(|(_, text)| text.contains(|letter: char| letter.is_ascii_digit()))
}

fn value_alone(known: &Known<'_>, today: PartialDate) -> f64 {
    let mut value = 0.0;
    if known.fact.starred {
        value += STARRED;
    }
    if has_number(known) {
        value += HAS_NUMBER;
    }
    if let Some(entry) = known.entry {
        value += RECENT * (1.0 - years_ago(entry, today) / YEARS_OF_RECENT).clamp(0.0, 1.0);
    }
    value
}

fn years_ago(entry: &Entry, today: PartialDate) -> f64 {
    let last = match entry.end {
        End::Current => return 0.0,
        End::On(date) => Some(date),
        End::Unknown => entry.start,
    };
    last.map_or(YEARS_OF_RECENT, |date| {
        f64::from(today.year() - date.year())
    })
}

#[cfg(test)]
mod tests {
    use lg_core::profile::Profile;
    use lg_jobs::requirement::requirements;

    use super::*;

    const POSTING: &str = "Requisitos\n- Capacitar personal\n- Corte de caja";

    fn profile() -> Profile {
        serde_json::from_str(
            r#"{
              "entries": [{ "id": "e1", "kind": "job", "organization": "Café Lindavista", "role": { "es": "Mesera" },
                "start": "2022", "end": "current",
                "facts": [
                  { "id": "f1", "words": { "es": "Organicé la fiesta de fin de año" } },
                  { "id": "f2", "words": { "es": "Capacité a 6 meseros nuevos" } },
                  { "id": "f3", "words": { "es": "Capacité a los cocineros" } },
                  { "id": "f4", "words": { "es": "Hice el corte de caja" } }
                ] }]
            }"#,
        )
        .expect("a profile")
    }

    fn chosen(wishes: &Wishes, of_entries: usize) -> Vec<Id> {
        let limits = Limits {
            of_entries,
            of_person: 1,
        };
        let today = PartialDate::Year(2026);
        select(
            &profile().confirmed(),
            POSTING,
            &requirements(POSTING),
            wishes,
            limits,
            today,
        )
        .into_iter()
        .map(|choice| choice.fact)
        .collect()
    }

    #[test]
    fn a_second_answer_to_the_same_requirement_is_worth_less() {
        let mut two = chosen(&Wishes::default(), 2);
        two.sort();
        assert_eq!(two, ["f2", "f4"]);
    }

    #[test]
    fn the_person_decides() {
        let wishes = Wishes {
            keep: BTreeSet::from(["f1".to_owned()]),
            leave_out: BTreeSet::from(["f2".to_owned()]),
        };
        let found = chosen(&wishes, 2);
        assert_eq!(found[0], "f1");
        assert!(!found.contains(&"f2".to_owned()));
    }
}
