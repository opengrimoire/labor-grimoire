//! Which facts answer each requirement.

use lg_core::profile::{Entry, EntryKind, Fact, FactKind, Id, Level, Profile, State};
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

/// The facts that answer one requirement, the best first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    /// Whether they answer it.
    pub answer: Answer,
    /// Their names.
    pub facts: Vec<Id>,
}

/// A confirmed fact with what it is about.
pub(crate) struct Known<'a> {
    pub(crate) entry: Option<&'a Entry>,
    pub(crate) fact: &'a Fact,
    own: Terms,
    around: Terms,
}

/// Everything confirmed in a profile, ready to compare with a job.
pub(crate) struct Comparison<'a> {
    pub(crate) known: Vec<Known<'a>>,
    weights: Weights,
}

impl<'a> Comparison<'a> {
    pub(crate) fn of(profile: &'a Profile) -> Self {
        let known: Vec<Known<'_>> = profile
            .all_facts()
            .filter(|(entry, fact)| {
                fact.state == State::Confirmed
                    && entry.is_none_or(|entry| entry.state == State::Confirmed)
            })
            .map(|(entry, fact)| {
                let mut own = Terms::default();
                for (_, text) in fact.words.iter() {
                    own.add(Terms::of(text));
                }
                let mut around = Terms::default();
                if let Some(entry) = entry {
                    around.add(Terms::of(&entry.organization));
                    for (_, text) in entry.role.iter() {
                        around.add(Terms::of(text));
                    }
                }
                Known {
                    entry,
                    fact,
                    own,
                    around,
                }
            })
            .collect();
        let weights = Weights::of(known.iter().map(|known| &known.own));
        Self { known, weights }
    }

    /// Returns how well a fact answers a requirement, from 0 to 1.
    pub(crate) fn fit(&self, known: &Known<'_>, asked: &Asked) -> f64 {
        if asked.condition == Some(Condition::Language)
            && let FactKind::Language { language, level } = &known.fact.kind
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

    /// Returns how close a fact is to a longer text, from 0 to 1.
    pub(crate) fn closeness(&self, known: &Known<'_>, text: &Terms) -> f64 {
        self.weights.closeness(&known.own, text)
    }
}

/// A requirement with what it is about.
pub(crate) struct Asked {
    terms: Terms,
    condition: Option<Condition>,
    languages: Vec<&'static str>,
    level: Option<Level>,
}

impl Asked {
    pub(crate) fn of(posting: &str, requirement: &Requirement) -> Self {
        let text = &posting[requirement.place.clone()];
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

/// Returns the answer of the profile to each requirement, in the same order.
#[must_use]
pub fn cover(profile: &Profile, posting: &str, requirements: &[Requirement]) -> Vec<Coverage> {
    let comparison = Comparison::of(profile);
    requirements
        .iter()
        .map(|requirement| {
            let asked = Asked::of(posting, requirement);
            let mut fits: Vec<(f64, &Id)> = comparison
                .known
                .iter()
                .map(|known| (comparison.fit(known, &asked), &known.fact.id))
                .filter(|(fit, _)| *fit >= CLOSE)
                .collect();
            // The sort is stable, so equal facts keep the order of the person.
            fits.sort_by(|one, other| other.0.total_cmp(&one.0));
            let answer = match fits.first() {
                Some((fit, _)) if *fit >= SHOWN => Answer::Shown,
                Some(_) => Answer::Unclear,
                // A profile often does not say a schedule or a place. That is not a gap.
                None if requirement.condition.is_some() => Answer::Unclear,
                None => Answer::Missing,
            };
            Coverage {
                answer,
                facts: fits.into_iter().map(|(_, id)| id.clone()).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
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
        cover(&profile(), posting, &requirements(posting))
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
