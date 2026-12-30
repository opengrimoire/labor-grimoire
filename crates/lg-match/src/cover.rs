//! Which facts answer each requirement.

use std::collections::BTreeSet;

use lg_core::profile::{Confirmed, Entry, EntryKind, Fact, FactKind, Id, Level};
use lg_jobs::job::Asked;
use lg_jobs::requirement::Condition;
use serde::{Deserialize, Serialize};

use crate::terms::{Terms, Weights, asks_for_depth, is_a_choice, languages};

/// From this part of its terms on, a fact answers a requirement.
const SHOWN: f64 = 0.6;
/// From this part on, a fact answers something close.
pub(crate) const CLOSE: f64 = 0.25;
/// How much the role and the employer of a fact count, next to its own words.
const PART_OF_ENTRY: f64 = 0.5;
/// How well a fact answers something that only the person can say: a part of it.
const IN_PART: f64 = f64::midpoint(CLOSE, SHOWN);

/// Whether the profile has something that answers a requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// Facts answer it.
    Shown,
    /// The app found no fact that answers all of it. The person decides.
    Unclear,
    /// The person said that they do not have it.
    Missing,
}

/// What answers one requirement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    /// The name of the requirement.
    pub requirement: Id,
    /// Whether something answers it.
    pub answer: Answer,
    /// The names of the facts and entries that answer it, the best first.
    pub facts: Vec<Id>,
    /// The names of those that answer only a part of it, or something close.
    pub close: Vec<Id>,
    /// The person said it, so it is not a proposal.
    pub is_own: bool,
}

/// A confirmed fact, or an entry without facts, with what it is about.
pub(crate) struct Known<'a> {
    pub(crate) entry: Option<&'a Entry>,
    /// Nothing means that the entry itself says it, as a course that is only a title.
    pub(crate) fact: Option<&'a Fact>,
    /// The name of the fact, or of the entry.
    pub(crate) id: &'a Id,
    own: Terms,
    around: Terms,
}

impl<'a> Known<'a> {
    fn of_fact(entry: Option<&'a Entry>, fact: &'a Fact) -> Self {
        let mut own = Terms::default();
        for (_, text) in fact.words.iter() {
            own.add(Terms::of(text));
        }
        Self {
            entry,
            fact: Some(fact),
            id: &fact.id,
            own,
            around: entry.map(names_of).unwrap_or_default(),
        }
    }

    /// The entry itself, without its facts.
    pub(crate) fn of_entry(entry: &'a Entry) -> Self {
        Self {
            entry: Some(entry),
            fact: None,
            id: &entry.id,
            own: names_of(entry),
            around: Terms::default(),
        }
    }
}

/// What the role and the organization of an entry are about.
fn names_of(entry: &Entry) -> Terms {
    let mut terms = Terms::of(&entry.organization);
    for (_, text) in entry.role.iter() {
        terms.add(Terms::of(text));
    }
    terms
}

/// Everything confirmed in a profile, ready to compare with a job.
pub(crate) struct Comparison<'a> {
    pub(crate) known: Vec<Known<'a>>,
    weights: Weights,
}

impl<'a> Comparison<'a> {
    pub(crate) fn of(profile: &'a Confirmed) -> Self {
        let mut known: Vec<Known<'_>> = profile
            .all_facts()
            .map(|(entry, fact)| Known::of_fact(entry, fact))
            .collect();
        let without_facts = profile
            .entries
            .iter()
            .filter(|entry| entry.facts.is_empty());
        known.extend(without_facts.map(Known::of_entry));
        let weights = Weights::of(known.iter().map(|known| &known.own));
        Self { known, weights }
    }

    /// A requirement, ready to compare. When the profile has nothing of what the person named as its answer, the app
    /// proposes again.
    pub(crate) fn need<'n>(&self, posting: &str, asked: &'n Asked) -> Need<'n> {
        let is_known = |id: &Id| {
            self.known
                .iter()
                .any(|known| known.id == id || known.entry.is_some_and(|entry| entry.id == *id))
        };
        let text = asked.requirement.words(posting);
        let (languages, level) = languages(text);
        Need {
            terms: Terms::of(text),
            asks_for_depth: asks_for_depth(text),
            condition: asked.requirement.condition,
            languages,
            level,
            is_a_choice: is_a_choice(text),
            answers: asked
                .answers
                .as_ref()
                .filter(|ids| ids.is_empty() || ids.iter().any(is_known)),
        }
    }

    /// Returns how well a fact answers a requirement, from 0 to 1.
    pub(crate) fn fit(&self, known: &Known<'_>, asked: &Need<'_>) -> f64 {
        if let Some(answers) = asked.answers {
            return if answers.contains(known.id) { 1.0 } else { 0.0 };
        }
        if asked.condition == Some(Condition::Language)
            && let Some(FactKind::Language { language, level }) = known.fact.map(|fact| &fact.kind)
        {
            return asked.fit_of_language(language, *level);
        }
        let own = self.weights.part(&asked.terms, &known.own);
        let mut all = known.own.clone();
        all.add(known.around.clone());
        let with_entry = self.weights.part(&asked.terms, &all);
        let is_study = known
            .entry
            .is_some_and(|entry| matches!(entry.kind, EntryKind::Study | EntryKind::Course));
        let around = if is_study { 1.0 } else { PART_OF_ENTRY };
        own + around * (with_entry - own)
    }

    /// Whether the person lacks one of several languages that a requirement asks for together. Then the others are only
    /// a part of the answer.
    fn lacks_a_language(&self, need: &Need<'_>) -> bool {
        let asks_for_all = need.condition == Some(Condition::Language)
            && need.answers.is_none()
            && need.languages.len() > 1
            && !need.is_a_choice;
        let has = |wanted: &str| {
            self.known.iter().any(|known| {
                matches!(
                    known.fact.map(|fact| &fact.kind),
                    Some(FactKind::Language { language, level })
                        if *language == wanted && need.fit_of_language(language, *level) >= 1.0
                )
            })
        };
        asks_for_all && !need.languages.iter().all(|language| has(language))
    }

    /// Returns how close two texts are, from 0 to 1.
    pub(crate) fn how_close(&self, one: &Terms, other: &Terms) -> f64 {
        self.weights.closeness(one, other)
    }

    /// Returns how close a fact is to a longer text, from 0 to 1.
    pub(crate) fn closeness(&self, known: &Known<'_>, text: &Terms) -> f64 {
        self.weights.closeness(&known.own, text)
    }
}

/// A requirement with what it is about.
pub(crate) struct Need<'a> {
    terms: Terms,
    condition: Option<Condition>,
    /// A profile says that the person knows something, and not how well.
    asks_for_depth: bool,
    languages: Vec<&'static str>,
    level: Option<Level>,
    /// One of the things that it names is enough.
    is_a_choice: bool,
    /// What the person says that answers it.
    answers: Option<&'a BTreeSet<Id>>,
}

impl Need<'_> {
    /// Returns how much a fact can answer. What the person did before does not say what they accept now, or who they
    /// are.
    fn most(&self) -> f64 {
        let is_personal = matches!(
            self.condition,
            Some(
                Condition::Schedule
                    | Condition::Place
                    | Condition::Permission
                    | Condition::Age
                    | Condition::Gender
            )
        );
        let is_deep = self.asks_for_depth && self.condition != Some(Condition::Language);
        if (is_personal || is_deep) && self.answers.is_none() {
            IN_PART
        } else {
            1.0
        }
    }

    fn fit_of_language(&self, language: &str, level: Option<Level>) -> f64 {
        /// The posting names a language but no level.
        const ENOUGH: Level = Level::B2;
        if !self.languages.contains(&language) {
            return 0.0;
        }
        match level {
            Some(level) if level >= self.level.unwrap_or(ENOUGH) => 1.0,
            _ => IN_PART,
        }
    }
}

/// Returns the answer of the profile to each requirement that counts, in the same order.
#[must_use]
pub fn cover(profile: &Confirmed, posting: &str, requirements: &[Asked]) -> Vec<Coverage> {
    let comparison = Comparison::of(profile);
    // What the person was can answer as well as what they did.
    let with_facts = profile
        .entries
        .iter()
        .filter(|entry| !entry.facts.is_empty());
    let entries: Vec<Known<'_>> = with_facts.map(Known::of_entry).collect();
    requirements
        .iter()
        .filter(|asked| asked.relevant)
        .map(|asked| {
            let need = comparison.need(posting, asked);
            let most = if comparison.lacks_a_language(&need) {
                IN_PART
            } else {
                need.most()
            };
            let mut fits: Vec<(f64, &Id)> = comparison
                .known
                .iter()
                .chain(&entries)
                .map(|known| (comparison.fit(known, &need).min(most), known.id))
                .filter(|(fit, _)| *fit >= CLOSE)
                .collect();
            // The sort is stable, so equal facts keep the order of the person.
            fits.sort_by(|one, other| other.0.total_cmp(&one.0));
            let enough = fits.partition_point(|(fit, _)| *fit >= SHOWN);
            let names = |fits: &[(f64, &Id)]| fits.iter().map(|(_, id)| (*id).clone()).collect();
            let is_own = need.answers.is_some();
            let answer = if enough > 0 {
                Answer::Shown
            } else if is_own {
                Answer::Missing
            } else {
                // The app can overlook an answer, and the mark can be wrong, so only the person says that it is missing.
                Answer::Unclear
            };
            Coverage {
                requirement: asked.id.clone(),
                answer,
                facts: names(&fits[..enough]),
                close: names(&fits[enough..]),
                is_own,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use lg_core::language::Language;
    use lg_core::profile::Profile;
    use lg_jobs::job::named;
    use lg_jobs::requirement::requirements;

    use super::*;

    fn profile() -> Profile {
        serde_json::from_str(
            r#"{
              "entries": [{ "id": "e1", "kind": "job", "organization": "Café Lindavista", "role": { "es": "Mesera" },
                "facts": [
                  { "id": "f1", "words": { "es": "Capacité a 6 meseros nuevos" } },
                  { "id": "f2", "words": { "es": "Hice el corte de caja" }, "state": "draft" }
                ] }],
              "facts": [
                { "id": "s1", "kind": "skill", "words": { "es": "Excel" } },
                { "id": "l1", "kind": "language", "language": "en", "level": "B1", "words": { "es": "Inglés intermedio" } }
              ]
            }"#,
        )
        .expect("a profile")
    }

    /// What the app proposes.
    fn answers(posting: &str) -> Vec<(Answer, Vec<Id>)> {
        let asked = named(requirements(posting));
        cover(&profile().confirmed(), posting, &asked)
            .into_iter()
            .map(|coverage| (coverage.answer, coverage.facts))
            .collect()
    }

    #[test]
    fn the_app_never_says_that_something_is_missing() {
        assert_eq!(answers("Requirements\n- SQL"), [(Answer::Unclear, vec![])]);
        let posting = "Requirements\n- SQL";
        let mut asked = named(requirements(posting));
        asked[0].is_confirmed = true;
        let found = cover(&profile().confirmed(), posting, &asked);
        assert_eq!(found[0].answer, Answer::Unclear);
    }

    #[test]
    fn what_the_person_was_answers_too() {
        assert_eq!(
            answers("Requisitos\n- Experiencia como mesera"),
            [(Answer::Shown, vec!["f1".to_owned(), "e1".to_owned()])]
        );
    }

    #[test]
    fn what_the_person_says_wins() {
        let posting = "Requisitos\n- Manejo de Excel";
        let say = |answers: &[&str]| {
            let mut asked = named(requirements(posting));
            asked[0].answers = Some(answers.iter().map(|id| (*id).to_owned()).collect());
            let coverage = cover(&profile().confirmed(), posting, &asked).remove(0);
            (coverage.answer, coverage.facts, coverage.is_own)
        };
        let s1 = vec!["s1".to_owned()];
        assert_eq!(answers(posting), [(Answer::Shown, s1.clone())]);
        assert_eq!(say(&[]), (Answer::Missing, vec![], true));
        assert_eq!(say(&["f1"]), (Answer::Shown, vec!["f1".to_owned()], true));
        // Without the fact that the person named, the app proposes again.
        assert_eq!(say(&["gone"]), (Answer::Shown, s1, false));
    }

    #[test]
    fn a_requirement_has_its_facts_in_another_language() {
        assert_eq!(
            answers("Requirements\n- Train new waiters\n- SQL"),
            [
                (Answer::Shown, vec!["f1".to_owned()]),
                (Answer::Unclear, vec![])
            ]
        );
    }

    #[test]
    fn a_lower_level_of_a_language_is_unclear() {
        let found = answers("Requisitos\n- Inglés avanzado\n- Inglés básico");
        assert_eq!(found[0].0, Answer::Unclear);
        assert_eq!(found[1].0, Answer::Shown);
    }

    #[test]
    fn one_of_two_languages_is_only_a_part_of_the_answer() {
        let found = |line: &str| answers(&format!("Requisitos\n- {line}"))[0].clone();
        assert_eq!(found("Inglés básico y francés"), (Answer::Unclear, vec![]));
        assert_eq!(found("Inglés básico o francés").0, Answer::Shown);
        assert_eq!(found("Inglés básico y/o francés").0, Answer::Shown);
        assert_eq!(found("Inglés básico").0, Answer::Shown);
    }

    #[test]
    fn a_thing_of_the_same_family_is_only_close() {
        let posting = "Requisitos\n- Manejo de Google Sheets\n- Excel avanzado";
        let asked = named(requirements(posting));
        for coverage in cover(&profile().confirmed(), posting, &asked) {
            assert_eq!(coverage.answer, Answer::Unclear);
            assert_eq!(coverage.close, ["s1"]);
        }
    }

    #[test]
    fn only_the_person_says_which_schedule_they_accept() {
        let mut profile = profile();
        profile.entries[0].facts[0]
            .words
            .set(Language::Es, "Trabajé fines de semana".to_owned());
        let posting = "Requisitos\n- Disponibilidad para trabajar fines de semana";
        let found = cover(&profile.confirmed(), posting, &named(requirements(posting)));
        assert_eq!(found[0].answer, Answer::Unclear);
        assert_eq!(found[0].close, ["f1"]);
    }

    #[test]
    fn a_draft_answers_nothing() {
        assert_eq!(
            answers("Requisitos\n- Corte de caja"),
            [(Answer::Unclear, vec![])]
        );
    }
}
