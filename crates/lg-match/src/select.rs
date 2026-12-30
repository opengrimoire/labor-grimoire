//! What goes in a CV for one job: the facts that answer the most of it, with less value for a second answer to the same
//! requirement, and around them what a CV always has.
//!
//! The decisions of the person change as little as possible. Keeping a line that is already there changes nothing else,
//! and leaving one out never brings another one in.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use lg_core::date::PartialDate;
use lg_core::profile::{Confirmed, End, Entry, EntryKind, FactKind, Id};
use lg_jobs::job::Asked;
use lg_jobs::plan::Plan;
use lg_jobs::requirement::Weight;
use serde::{Deserialize, Serialize};

use crate::cover::{CLOSE, Comparison, Known, Need};
use crate::terms::Terms;

/// How much a requirement counts.
const REQUIRED: f64 = 1.0;
const WANTED: f64 = 0.6;
/// What a fact is worth apart from the requirements. Each number is small next to one whole requirement.
const CLOSE_TO_THE_JOB: f64 = 0.8;
const STARRED: f64 = 0.15;
const HAS_NUMBER: f64 = 0.05;
const RECENT: f64 = 0.15;
/// After these years, a job is no longer recent. Until then it always has a line.
const YEARS_OF_RECENT: i16 = 10;

/// How many lines fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// What the person did in jobs, studies and other entries.
    pub of_entries: usize,
    /// Skills, certificates and licenses.
    pub of_person: usize,
}

impl Limits {
    /// The most that a number of pages can hold.
    #[must_use]
    pub const fn of(pages: usize) -> Self {
        Self {
            of_entries: 14 * pages,
            of_person: 12 * pages,
        }
    }
}

impl Default for Limits {
    /// One page.
    fn default() -> Self {
        Self::of(1)
    }
}

/// Why something is in the document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Reason {
    /// The person keeps it.
    Kept,
    /// It answers a requirement.
    Answers {
        /// The name of the requirement.
        requirement: Id,
    },
    /// The person marked it as important.
    Starred,
    /// It has a number.
    HasNumber,
    /// It is a job of the last years, and without it the CV has a gap.
    NoGap,
    /// Every CV has it, as the studies and the languages.
    Usual,
    /// Of the introductions, it is the closest one to the job.
    Closest,
    /// Lines under it are in the document.
    HoldsLines,
    /// There was space for it.
    Space,
}

/// Something of the profile that is in the document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// Its name.
    pub id: Id,
    /// Why it is here, the strongest reason first. There is at least one.
    pub reasons: Vec<Reason>,
}

/// What a document has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// The introduction.
    pub introduction: Option<Choice>,
    /// The jobs, studies and similar, in the order of the profile. Each chosen fact of an entry has its entry here.
    pub entries: Vec<Choice>,
    /// The facts, in the order that they have inside their entry or section.
    pub facts: Vec<Choice>,
}

/// Everything that can go in a document, ordered by its use for one job.
#[derive(Debug)]
pub struct Ranking {
    introduction: Option<Choice>,
    /// The one that the app chooses alone.
    closest: Option<Choice>,
    entries: Vec<RankedEntry>,
    of_entries: Vec<Line>,
    of_person: Vec<Line>,
    /// What stays without a place in the ranking.
    usual: Vec<Line>,
    limits: Limits,
    order: BTreeMap<Id, usize>,
}

#[derive(Debug)]
struct RankedEntry {
    choice: Choice,
    /// It has a line, also without facts.
    stays: bool,
    is_kept: bool,
    is_left_out: bool,
}

/// A fact, or an entry without facts, with its use.
#[derive(Clone, Debug)]
struct Line {
    choice: Choice,
    /// The place of its entry in the profile.
    entry: Option<usize>,
    /// The entry itself is the line.
    is_entry: bool,
    /// Its use when nothing else is chosen.
    worth: f64,
    is_kept: bool,
    is_left_out: bool,
}

/// Orders the facts of a profile by their use for a job.
///
/// The same input always gives the same result. `today` says which jobs are recent.
#[must_use]
pub fn rank(
    profile: &Confirmed,
    posting: &str,
    requirements: &[Asked],
    plan: &Plan,
    limits: Limits,
    today: PartialDate,
) -> Ranking {
    let comparison = Comparison::of(profile);
    let job = Needs::of(&comparison, posting, requirements);
    let entries = profile
        .entries
        .iter()
        .map(|entry| ranked_entry(&comparison, &job, plan, entry, today))
        .collect::<Vec<_>>();
    let place_of = |id: &Id| profile.entries.iter().position(|entry| entry.id == *id);
    let mut of_entries = Vec::new();
    let mut of_person = Vec::new();
    let mut usual = Vec::new();
    for known in &comparison.known {
        let entry = known.entry.and_then(|entry| place_of(&entry.id));
        if known
            .fact
            .is_some_and(|fact| fact.words.iter().all(|(_, text)| text.trim().is_empty()))
        {
            continue;
        }
        // An entry without facts is a line only when nothing else gives it one.
        if known.fact.is_none() && entry.is_some_and(|place| entries[place].stays) {
            continue;
        }
        let candidate = candidate(&comparison, &job, plan, known, entry, today);
        let is_language = known
            .fact
            .is_some_and(|fact| matches!(fact.kind, FactKind::Language { .. }));
        if is_language {
            let mut line = candidate.line;
            if line.choice.reasons == [Reason::Space] {
                line.choice.reasons = vec![Reason::Usual];
            }
            usual.push(line);
        } else if entry.is_some() {
            of_entries.push(candidate);
        } else {
            of_person.push(candidate);
        }
    }
    let mut open = vec![1.0; job.weights.len()];
    Ranking {
        introduction: introduction(&comparison, profile, plan, &job.whole),
        closest: introduction(&comparison, profile, &Plan::default(), &job.whole),
        entries,
        of_entries: ranked(of_entries, limits.of_entries, &job.weights, &mut open),
        of_person: ranked(of_person, limits.of_person, &job.weights, &mut open),
        usual,
        limits,
        order: plan
            .order
            .iter()
            .enumerate()
            .map(|(place, id)| (id.clone(), place))
            .collect(),
    }
}

impl Ranking {
    /// What a document has when only the best lines of the entries fit. What the person keeps is always there.
    #[must_use]
    pub fn best(&self, of_entries: usize) -> Selection {
        self.selection(of_entries, true)
    }

    /// As [`Ranking::best`], but as if the person had decided nothing. It tells how much space there is.
    #[must_use]
    pub fn undecided(&self, of_entries: usize) -> Selection {
        self.selection(of_entries, false)
    }

    /// The most lines of entries that a document can have, apart from those that the person keeps.
    #[must_use]
    pub fn most(&self) -> usize {
        self.of_entries.len().min(self.limits.of_entries)
    }

    fn selection(&self, of_entries: usize, is_decided: bool) -> Selection {
        let mut lines = first(&self.of_entries, of_entries, is_decided);
        lines.extend(first(&self.of_person, self.limits.of_person, is_decided));
        let usual = self.usual.iter();
        lines.extend(usual.filter(|line| !is_decided || line.is_kept || !line.is_left_out));
        lines.sort_by(|one, other| {
            let place = |line: &Line| self.order.get(&line.choice.id).copied();
            let place = |line| place(line).unwrap_or(usize::MAX);
            let by_worth = other.worth.total_cmp(&one.worth);
            place(one).cmp(&place(other)).then(by_worth)
        });
        let with_lines: BTreeSet<usize> = lines.iter().filter_map(|line| line.entry).collect();
        let entries = self
            .entries
            .iter()
            .enumerate()
            .filter(|(place, entry)| {
                with_lines.contains(place)
                    || (is_decided && entry.is_kept)
                    || (entry.stays && !(is_decided && entry.is_left_out))
            })
            .map(|(place, entry)| {
                // An entry without facts has the reasons of a line.
                let is_own = |line: &&&Line| line.is_entry && line.entry == Some(place);
                let own = lines.iter().find(is_own).map(|line| &line.choice);
                own.filter(|_| entry.choice.reasons == [Reason::HoldsLines])
                    .unwrap_or(&entry.choice)
                    .clone()
            })
            .collect();
        Selection {
            introduction: if is_decided {
                &self.introduction
            } else {
                &self.closest
            }
            .clone(),
            entries,
            facts: lines
                .into_iter()
                .filter(|line| !line.is_entry)
                .map(|line| line.choice.clone())
                .collect(),
        }
    }
}

/// The best lines, with those that the person keeps in the place of the weakest ones.
fn first(ranked: &[Line], limit: usize, is_decided: bool) -> Vec<&Line> {
    if !is_decided {
        return ranked.iter().take(limit).collect();
    }
    let mut lines: Vec<&Line> = ranked
        .iter()
        .enumerate()
        .filter(|(place, line)| line.is_kept || (*place < limit && !line.is_left_out))
        .map(|(_, line)| line)
        .collect();
    while lines.len() > limit {
        let Some(weakest) = lines.iter().rposition(|line| !line.is_kept) else {
            break;
        };
        lines.remove(weakest);
    }
    lines
}

/// What a job is about: its requirements, or all of its text when it has none.
pub(crate) fn whole(posting: &str, requirements: &[Asked]) -> Terms {
    let mut whole = Terms::default();
    for asked in requirements.iter().filter(|asked| asked.relevant) {
        whole.add(Terms::of(asked.requirement.words(posting)));
    }
    if whole.is_empty() {
        whole = Terms::of(posting);
    }
    whole
}

/// A job with what it asks, ready to compare.
struct Needs<'a> {
    needs: Vec<(Id, Need<'a>)>,
    weights: Vec<f64>,
    /// What all requirements are about.
    whole: Terms,
}

impl<'a> Needs<'a> {
    fn of(comparison: &Comparison<'_>, posting: &str, all: &'a [Asked]) -> Self {
        let requirements = || all.iter().filter(|asked| asked.relevant);
        Self {
            needs: requirements()
                .map(|asked| (asked.id.clone(), comparison.need(posting, asked)))
                .collect(),
            weights: requirements()
                .map(|asked| match asked.requirement.weight {
                    Weight::Required => REQUIRED,
                    Weight::Wanted => WANTED,
                })
                .collect(),
            whole: whole(posting, all),
        }
    }

    /// How well something answers each requirement.
    fn fits(&self, comparison: &Comparison<'_>, known: &Known<'_>) -> Vec<f64> {
        self.needs
            .iter()
            .map(|(_, need)| comparison.fit(known, need))
            .collect()
    }

    /// The requirements that something answers, the best answer first.
    fn answers(&self, fits: &[f64]) -> impl Iterator<Item = Reason> {
        let mut answers: Vec<(&Id, f64)> = self
            .needs
            .iter()
            .zip(fits)
            .map(|((id, _), fit)| (id, *fit))
            .filter(|(_, fit)| *fit >= CLOSE)
            .collect();
        answers.sort_by(|one, other| other.1.total_cmp(&one.1));
        answers.into_iter().map(|(id, _)| Reason::Answers {
            requirement: id.clone(),
        })
    }
}

struct Candidate {
    line: Line,
    /// How well it answers each requirement.
    fits: Vec<f64>,
    /// What it is worth without them.
    alone: f64,
}

impl Candidate {
    /// Its use, when `open` is the part of each requirement that no better line answers.
    fn value(&self, weights: &[f64], open: &[f64]) -> f64 {
        let answers: f64 = self
            .fits
            .iter()
            .zip(weights)
            .zip(open)
            .map(|((fit, weight), open)| fit * weight * open)
            .sum();
        answers + self.alone
    }
}

fn candidate(
    comparison: &Comparison<'_>,
    job: &Needs<'_>,
    plan: &Plan,
    known: &Known<'_>,
    entry: Option<usize>,
    today: PartialDate,
) -> Candidate {
    let is_in = |names: &BTreeSet<Id>| names.contains(known.id);
    let is_kept = is_in(&plan.keep);
    let fits = job.fits(comparison, known);
    let mut reasons = Vec::new();
    if is_kept {
        reasons.push(Reason::Kept);
    }
    reasons.extend(job.answers(&fits));
    if known.fact.is_some_and(|fact| fact.starred) {
        reasons.push(Reason::Starred);
    }
    if has_number(known) {
        reasons.push(Reason::HasNumber);
    }
    if reasons.is_empty() {
        reasons.push(Reason::Space);
    }
    let mut candidate = Candidate {
        alone: CLOSE_TO_THE_JOB * comparison.closeness(known, &job.whole)
            + value_alone(known, today),
        line: Line {
            choice: Choice {
                id: known.id.clone(),
                reasons,
            },
            entry,
            is_entry: known.fact.is_none(),
            worth: 0.0,
            is_kept,
            // A line goes with its entry, unless the person keeps the line.
            is_left_out: is_in(&plan.leave_out)
                || known
                    .entry
                    .is_some_and(|entry| plan.leave_out.contains(&entry.id)),
        },
        fits,
    };
    candidate.line.worth = candidate.value(&job.weights, &vec![1.0; job.weights.len()]);
    candidate
}

fn has_answer(fits: &[f64]) -> bool {
    fits.iter().any(|fit| *fit >= CLOSE)
}

/// Takes the best line again and again, and at the end those that the person keeps.
fn ranked(
    mut candidates: Vec<Candidate>,
    limit: usize,
    weights: &[f64],
    open: &mut [f64],
) -> Vec<Line> {
    let mut lines = Vec::new();
    while !candidates.is_empty() && lines.len() < limit {
        let mut best = 0;
        let mut most = candidates[0].value(weights, open);
        for (index, candidate) in candidates.iter().enumerate().skip(1) {
            let value = candidate.value(weights, open);
            // Only a better line wins, so equal lines keep the order of the person.
            if value > most {
                (best, most) = (index, value);
            }
        }
        let candidate = candidates.remove(best);
        for (open, fit) in open.iter_mut().zip(&candidate.fits) {
            *open *= 1.0 - fit;
        }
        lines.push(candidate.line);
    }
    let others = candidates.into_iter().map(|candidate| candidate.line);
    lines.extend(others.filter(|line| line.is_kept));
    lines
}

/// Says whether an entry has a line without any fact, and why.
fn ranked_entry(
    comparison: &Comparison<'_>,
    job: &Needs<'_>,
    plan: &Plan,
    entry: &Entry,
    today: PartialDate,
) -> RankedEntry {
    let is_kept = plan.keep.contains(&entry.id);
    let own = Known::of_entry(entry);
    let fits = job.fits(comparison, &own);
    let mut reasons = Vec::new();
    if is_kept {
        reasons.push(Reason::Kept);
    }
    reasons.extend(job.answers(&fits));
    let stays = match entry.kind {
        EntryKind::Study => {
            reasons.push(Reason::Usual);
            true
        }
        EntryKind::Job if is_recent(entry, today) => {
            reasons.push(Reason::NoGap);
            true
        }
        EntryKind::Job => {
            let mut facts = comparison.known.iter().filter(|known| {
                known.fact.is_some() && known.entry.is_some_and(|other| other.id == entry.id)
            });
            has_answer(&fits) || facts.any(|known| has_answer(&job.fits(comparison, known)))
        }
        EntryKind::Project | EntryKind::Course | EntryKind::Volunteer => false,
    };
    if reasons.is_empty() {
        reasons.push(Reason::HoldsLines);
    }
    RankedEntry {
        choice: Choice {
            id: entry.id.clone(),
            reasons,
        },
        stays,
        is_kept,
        is_left_out: plan.leave_out.contains(&entry.id),
    }
}

/// The introduction that the person keeps, or the closest one to the job. The first one wins between equal ones. When the
/// person leaves out the closest one, there is none.
fn introduction(
    comparison: &Comparison<'_>,
    profile: &Confirmed,
    plan: &Plan,
    whole: &Terms,
) -> Option<Choice> {
    let is_kept = |id: &Id| plan.keep.contains(id);
    let mut found: Vec<_> = profile
        .introductions
        .iter()
        .map(|one| {
            let mut terms = Terms::of(&one.direction);
            for (_, text) in one.words.iter() {
                terms.add(Terms::of(text));
            }
            (one, comparison.how_close(&terms, whole))
        })
        .collect();
    // The sort is stable.
    found.sort_by(|(one, near), (other, far)| {
        let by_wish = Reverse(is_kept(&one.id)).cmp(&Reverse(is_kept(&other.id)));
        by_wish.then(far.total_cmp(near))
    });
    let reason = |id: &Id| {
        if is_kept(id) {
            Reason::Kept
        } else if profile.introductions.len() > 1 {
            Reason::Closest
        } else {
            Reason::Usual
        }
    };
    let (one, _) = found.first()?;
    let is_left_out = !is_kept(&one.id) && plan.leave_out.contains(&one.id);
    (!is_left_out).then(|| Choice {
        id: one.id.clone(),
        reasons: vec![reason(&one.id)],
    })
}

fn has_number(known: &Known<'_>) -> bool {
    known.fact.is_some_and(|fact| {
        fact.words
            .iter()
            .any(|(_, text)| text.contains(|letter: char| letter.is_ascii_digit()))
    })
}

fn value_alone(known: &Known<'_>, today: PartialDate) -> f64 {
    let mut value = 0.0;
    if known.fact.is_some_and(|fact| fact.starred) {
        value += STARRED;
    }
    if has_number(known) {
        value += HAS_NUMBER;
    }
    if let Some(entry) = known.entry {
        let part = f64::from(years_ago(entry, today)) / f64::from(YEARS_OF_RECENT);
        value += RECENT * (1.0 - part).clamp(0.0, 1.0);
    }
    value
}

/// How long ago an entry ended. Without any date, it counts as the first one that is not recent.
fn years_ago(entry: &Entry, today: PartialDate) -> i16 {
    let last = match entry.end {
        End::Current => return 0,
        End::On(date) => Some(date),
        End::Unknown => entry.start,
    };
    last.map_or(YEARS_OF_RECENT, |date| today.year() - date.year())
}

/// Whether a job is one of the last years. Nobody knows it for a job without an end, and then it is.
fn is_recent(entry: &Entry, today: PartialDate) -> bool {
    entry.end == End::Unknown || years_ago(entry, today) <= YEARS_OF_RECENT
}

#[cfg(test)]
mod tests {
    use lg_core::profile::Profile;
    use lg_jobs::job::named;
    use lg_jobs::requirement::requirements;

    use super::*;

    const POSTING: &str = "Requisitos\n- Capacitar personal\n- Corte de caja";
    const TODAY: PartialDate = PartialDate::Year(2026);

    fn profile() -> Profile {
        serde_json::from_str(
            r#"{
              "introductions": [
                { "id": "i1", "direction": "cocina", "words": { "es": "Cocino desde hace años" } },
                { "id": "i2", "direction": "sala", "words": { "es": "Capacito personal y cierro la caja" } }
              ],
              "entries": [
                { "id": "e1", "kind": "job", "organization": "Café Lindavista", "role": { "es": "Mesera" },
                  "start": "2022", "end": "current",
                  "facts": [
                    { "id": "f1", "words": { "es": "Organicé la fiesta de fin de año" } },
                    { "id": "f2", "words": { "es": "Capacité a 6 meseros nuevos" } },
                    { "id": "f3", "words": { "es": "Capacité a los cocineros" } },
                    { "id": "f4", "words": { "es": "Hice el corte de caja" } }
                  ] },
                { "id": "e2", "kind": "job", "organization": "Viveros Tlaloc", "role": { "es": "Jardinero" },
                  "start": "2017", "end": "2018", "facts": [{ "id": "f5", "words": { "es": "Regué las plantas" } }] },
                { "id": "e3", "kind": "job", "organization": "Imprenta Sur", "role": { "es": "Ayudante" },
                  "start": "2009", "end": "2011", "facts": [{ "id": "f6", "words": { "es": "Doblé folletos" } }] },
                { "id": "e4", "kind": "study", "organization": "Prepa 7", "role": { "es": "Bachillerato" },
                  "start": "2004", "end": "2007" },
                { "id": "e5", "kind": "course", "organization": "", "role": { "es": "Corte de caja y ventas" } },
                { "id": "e6", "kind": "course", "organization": "", "role": { "es": "Fotografía de aves" } }
              ],
              "facts": [
                { "id": "l1", "kind": "language", "language": "es", "level": "native", "words": { "es": "Español" } }
              ]
            }"#,
        )
        .expect("a profile")
    }

    fn ranking(plan: &Plan) -> Ranking {
        rank(
            &profile().confirmed(),
            POSTING,
            &named(requirements(POSTING)),
            plan,
            Limits::default(),
            TODAY,
        )
    }

    fn names(choices: &[Choice]) -> Vec<&str> {
        choices.iter().map(|choice| choice.id.as_str()).collect()
    }

    fn plan(keep: &[&str], leave_out: &[&str]) -> Plan {
        let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        Plan {
            keep: set(keep),
            leave_out: set(leave_out),
            ..Plan::default()
        }
    }

    #[test]
    fn a_second_answer_to_the_same_requirement_is_worth_less() {
        let chosen = ranking(&Plan::default()).best(2);
        let mut two = names(&chosen.facts);
        two.sort_unstable();
        assert_eq!(two, ["f2", "f4", "l1"]);
    }

    #[test]
    fn recent_jobs_and_studies_stay_as_one_line_and_an_old_job_that_answers_nothing_does_not() {
        let chosen = ranking(&Plan::default()).best(1);
        assert_eq!(names(&chosen.entries), ["e1", "e2", "e4"]);
        assert_eq!(chosen.entries[1].reasons, [Reason::NoGap]);
        assert_eq!(chosen.entries[2].reasons, [Reason::Usual]);
        // With space, its facts bring it back.
        let chosen = ranking(&Plan::default()).best(14);
        assert!(names(&chosen.entries).contains(&"e3"));
    }

    #[test]
    fn a_course_without_facts_is_a_line_when_it_answers_something() {
        let chosen = ranking(&Plan::default()).best(4);
        let entries = names(&chosen.entries);
        assert!(entries.contains(&"e5") && !entries.contains(&"e6"));
        let course = chosen
            .entries
            .iter()
            .find(|choice| choice.id == "e5")
            .expect("the course");
        assert_eq!(
            course.reasons[0],
            Reason::Answers {
                requirement: "q2".to_owned()
            }
        );
        assert!(!names(&chosen.facts).contains(&"e5"));
    }

    #[test]
    fn keeping_a_line_that_is_there_changes_nothing_else() {
        let before = ranking(&Plan::default()).best(3);
        for id in names(&before.facts) {
            let after = ranking(&plan(&[id], &[])).best(3);
            assert_eq!(names(&after.facts), names(&before.facts), "{id}");
            assert_eq!(names(&after.entries), names(&before.entries), "{id}");
        }
    }

    #[test]
    fn leaving_a_line_out_never_brings_another_one_in() {
        let before = ranking(&Plan::default()).best(3);
        for id in names(&before.facts) {
            let after = ranking(&plan(&[], &[id])).best(3);
            let mut expected = names(&before.facts);
            expected.retain(|other| *other != id);
            assert_eq!(names(&after.facts), expected);
        }
    }

    #[test]
    fn a_kept_line_takes_the_place_of_the_weakest_one() {
        let chosen = ranking(&plan(&["f1"], &[])).best(2);
        let facts = names(&chosen.facts);
        assert!(facts.contains(&"f1"));
        assert_eq!(facts.len(), 3);
        // It stays also when nothing else fits.
        assert_eq!(
            names(&ranking(&plan(&["f1"], &[])).best(0).facts),
            ["f1", "l1"]
        );
    }

    #[test]
    fn an_entry_goes_with_its_lines_unless_the_person_keeps_one() {
        let chosen = ranking(&plan(&[], &["e1"])).best(14);
        assert!(!names(&chosen.entries).contains(&"e1"));
        assert!(!names(&chosen.facts).contains(&"f2"));
        let chosen = ranking(&plan(&["f3"], &["e1"])).best(14);
        assert!(names(&chosen.entries).contains(&"e1"));
        assert!(names(&chosen.facts).contains(&"f3") && !names(&chosen.facts).contains(&"f2"));
    }

    #[test]
    fn the_person_arranges_the_lines_and_a_new_one_goes_after_them() {
        let arranged = Plan {
            order: ["f3", "f4", "f2"].map(str::to_owned).to_vec(),
            ..Plan::default()
        };
        let chosen = ranking(&arranged).best(14);
        let facts: Vec<&str> = names(&chosen.facts)
            .into_iter()
            .filter(|id| ["f1", "f2", "f3", "f4"].contains(id))
            .collect();
        assert_eq!(facts, ["f3", "f4", "f2", "f1"]);
    }

    #[test]
    fn the_introduction_is_the_closest_one_or_the_one_of_the_person() {
        let introduction = |plan: &Plan| {
            ranking(plan)
                .best(3)
                .introduction
                .map(|choice| (choice.id, choice.reasons))
        };
        let closest = Some(("i2".to_owned(), vec![Reason::Closest]));
        assert_eq!(introduction(&Plan::default()), closest);
        let kept = Some(("i1".to_owned(), vec![Reason::Kept]));
        assert_eq!(introduction(&plan(&["i1"], &[])), kept);
        assert_eq!(introduction(&plan(&[], &["i2"])), None);
    }

    #[test]
    fn a_job_without_an_end_is_never_old() {
        let mut entry = profile().entries[2].clone();
        entry.end = End::Unknown;
        assert!(is_recent(&entry, TODAY));
        entry.end = End::On(PartialDate::Year(2016));
        assert!(is_recent(&entry, TODAY));
        entry.end = End::On(PartialDate::Year(2015));
        assert!(!is_recent(&entry, TODAY));
    }
}
