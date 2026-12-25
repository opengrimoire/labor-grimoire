//! Which facts answer each requirement.

use lg_core::profile::{Confirmed, Entry, EntryKind, Fact, FactKind, Id, Level};
use lg_jobs::job::Asked;
use lg_jobs::requirement::{Condition, Requirement};
use serde::{Deserialize, Serialize};

use crate::terms::{Terms, Weights, languages};

/// From this part of its terms on, a fact answers a requirement.
const SHOWN: f64 = 0.6;
/// From this part on, a fact answers something close.
const CLOSE: f64 = 0.25;
/// How much the role and the employer of a fact count, next to its own words.
const PART_OF_ENTRY: f64 = 0.5;

/// Whether the profile has something that answers a requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// Facts answer it.
    Shown,
    /// A fact answers a part of it or something close, or it is a condition that the profile does not mention. The
    /// person decides.
    Unclear,
    /// Nothing in the profile answers it.
    Missing,
}

/// What answers one requirement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    /// The name of the requirement.
    pub requirement: Id,
    /// Whether they answer it.
    pub answer: Answer,
    /// The names of the facts, the best first. An entry without facts, as a course that is only a title, is one too.
    pub facts: Vec<Id>,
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

    /// Returns how well a fact answers a requirement, from 0 to 1.
    pub(crate) fn fit(&self, known: &Known<'_>, asked: &Need) -> f64 {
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
pub(crate) struct Need {
    terms: Terms,
    condition: Option<Condition>,
    languages: Vec<&'static str>,
    level: Option<Level>,
}

impl Need {
    pub(crate) fn of(posting: &str, requirement: &Requirement) -> Self {
        let text = requirement.words(posting);
        let (languages, level) = languages(text);
        Self {
            terms: Terms::of(text),
            condition: requirement.condition,
            languages,
            level,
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
            _ => f64::midpoint(CLOSE, SHOWN),
        }
    }
}

/// Returns the answer of the profile to each requirement that counts, in the same order.
#[must_use]
pub fn cover(profile: &Confirmed, posting: &str, requirements: &[Asked]) -> Vec<Coverage> {
    let comparison = Comparison::of(profile);
    requirements
        .iter()
        .filter(|asked| asked.relevant)
        .map(|asked| {
            let need = Need::of(posting, &asked.requirement);
            let mut fits: Vec<(f64, &Id)> = comparison
                .known
                .iter()
                .map(|known| (comparison.fit(known, &need), known.id))
                .filter(|(fit, _)| *fit >= CLOSE)
                .collect();
            // The sort is stable, so equal facts keep the order of the person.
            fits.sort_by(|one, other| other.0.total_cmp(&one.0));
            let answer = match fits.first() {
                Some((fit, _)) if *fit >= SHOWN => Answer::Shown,
                Some(_) => Answer::Unclear,
                // A profile often does not say a schedule or a place. That is not a gap.
                None if asked.requirement.condition.is_some() => Answer::Unclear,
                None => Answer::Missing,
            };
            Coverage {
                requirement: asked.id.clone(),
                answer,
                facts: fits.into_iter().map(|(_, id)| id.clone()).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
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

    fn answers(posting: &str) -> Vec<(Answer, Vec<Id>)> {
        cover(
            &profile().confirmed(),
            posting,
            &named(requirements(posting)),
        )
        .into_iter()
        .map(|coverage| (coverage.answer, coverage.facts))
        .collect()
    }

    #[test]
    fn a_requirement_has_its_facts_in_another_language() {
        assert_eq!(
            answers("Requirements\n- Train new waiters\n- SQL"),
            [
                (Answer::Shown, vec!["f1".to_owned()]),
                (Answer::Missing, vec![])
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
    fn a_draft_answers_nothing() {
        assert_eq!(
            answers("Requisitos\n- Corte de caja"),
            [(Answer::Missing, vec![])]
        );
    }
}
