//! What the app puts in a letter that nobody began: the closest paragraphs that the person keeps, and the facts that
//! answer the job.

use std::collections::{BTreeMap, BTreeSet};

use lg_core::language::Language;
use lg_core::letter::{Paragraph, Place};
use lg_core::profile::{Confirmed, Fact, FactKind, Id};
use lg_jobs::job::Asked;
use lg_jobs::requirement::{Condition, Weight};

use crate::cover::{Comparison, cover};
use crate::select::whole;
use crate::terms::Terms;

/// The most facts that the app proposes. A letter is short, and the CV has the other ones.
const MOST_FACTS: usize = 3;

/// What a letter begins with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proposal {
    /// The paragraph of each place that has one.
    pub paragraphs: BTreeMap<Place, Id>,
    /// The facts, those that answer what the job requires first.
    pub facts: Vec<Id>,
}

/// Chooses the paragraphs and the facts of a letter. All of them have words in its language.
#[must_use]
pub fn propose(
    profile: &Confirmed,
    posting: &str,
    requirements: &[Asked],
    paragraphs: &[Paragraph],
    language: Language,
) -> Proposal {
    let comparison = Comparison::of(profile);
    let whole = whole(posting, requirements);
    let closest = |place: Place| {
        let mut best: Option<(f64, &Id)> = None;
        let written = paragraphs
            .iter()
            .filter(|one| one.place == place)
            .filter_map(|one| Some((&one.id, one.words.get(language)?)));
        // The newest one wins between equal ones.
        for (id, text) in written {
            let near = comparison.how_close(&Terms::of(text), &whole);
            if best.is_none_or(|(nearest, _)| near >= nearest) {
                best = Some((near, id));
            }
        }
        best.map(|(_, id)| (place, id.clone()))
    };
    Proposal {
        paragraphs: Place::ALL
            .into_iter()
            .filter(|place| place.is_kept())
            .filter_map(closest)
            .collect(),
        facts: facts(profile, posting, requirements, language),
    }
}

/// Whether a letter can have a fact: something that the person did, with words in the language.
#[must_use]
pub fn is_for_letter(fact: &Fact, language: Language) -> bool {
    fact.kind == FactKind::Statement && fact.words.get(language).is_some()
}

/// Every fact that a letter can have. Those that are closest to what the job asks are first.
#[must_use]
pub fn closest(
    profile: &Confirmed,
    posting: &str,
    requirements: &[Asked],
    language: Language,
) -> Vec<Id> {
    let comparison = Comparison::of(profile);
    let whole = whole(posting, requirements);
    let mut near: Vec<(f64, &Id)> = comparison
        .known
        .iter()
        .filter(|known| known.fact.is_some_and(|fact| is_for_letter(fact, language)))
        .map(|known| (comparison.closeness(known, &whole), known.id))
        .collect();
    // The sort is stable, so equal ones stay in the order of the profile.
    near.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    near.into_iter().map(|(_, id)| id.clone()).collect()
}

/// The best fact of each requirement, without a second one for the same requirement.
fn facts(
    profile: &Confirmed,
    posting: &str,
    requirements: &[Asked],
    language: Language,
) -> Vec<Id> {
    let of = |id: &Id| requirements.iter().find(|asked| asked.id == *id);
    let mut covered: Vec<_> = cover(profile, posting, requirements)
        .into_iter()
        .filter_map(|coverage| {
            let requirement = &of(&coverage.requirement)?.requirement;
            // A letter never says the age or the gender of the person, not even through a fact.
            let is_private = matches!(
                requirement.condition,
                Some(Condition::Age | Condition::Gender)
            );
            (!is_private).then_some((requirement.weight != Weight::Required, coverage.facts))
        })
        .collect();
    // The sort is stable, so the other order is the one of the posting.
    covered.sort_by_key(|(is_wanted, _)| *is_wanted);
    let able: BTreeSet<&Id> = profile
        .all_facts()
        .map(|(_, fact)| fact)
        .filter(|fact| is_for_letter(fact, language))
        .map(|fact| &fact.id)
        .collect();
    let mut chosen: Vec<Id> = Vec::new();
    for (_, facts) in covered {
        let new = facts
            .into_iter()
            .find(|id| able.contains(id) && !chosen.contains(id));
        chosen.extend(new);
        if chosen.len() == MOST_FACTS {
            break;
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use lg_core::language::Words;
    use lg_core::profile::Profile;
    use lg_jobs::job::named;
    use lg_jobs::requirement::requirements;

    use super::*;

    fn profile() -> Confirmed {
        let profile: Profile = serde_json::from_str(
            r#"{
              "entries": [{ "id": "e1", "kind": "job", "organization": "Café Lindavista", "role": { "es": "Mesera" },
                "facts": [
                  { "id": "f1", "words": { "es": "Organicé la fiesta de fin de año" } },
                  { "id": "f2", "words": { "es": "Capacité a 6 meseros nuevos", "en": "Trained 6 new waiters" } },
                  { "id": "f3", "words": { "es": "Hice el corte de caja" } },
                  { "id": "f4", "words": { "es": "Hice inventarios cada semana" } }
                ] }],
              "facts": [{ "id": "s1", "kind": "skill", "words": { "es": "Excel" } }]
            }"#,
        )
        .expect("a profile");
        profile.confirmed()
    }

    const POSTING: &str = "Requisitos\n- Corte de caja\n- Capacitar meseros\n- Manejo de Excel\nDeseable\n- Inventarios";

    #[test]
    fn the_facts_that_are_closest_to_the_job_are_offered_first() {
        let asked = named(requirements(POSTING));
        let offered = closest(&profile(), POSTING, &asked, Language::Es);
        assert_eq!(offered.len(), 4);
        assert_eq!(offered[3], "f1");
        assert_eq!(closest(&profile(), POSTING, &asked, Language::En), ["f2"]);
    }

    fn paragraph(id: &str, place: Place, language: Language, text: &str) -> Paragraph {
        Paragraph {
            id: id.to_owned(),
            place,
            words: Words::one(language, text),
            on: jiff::civil::date(2026, 3, 2),
        }
    }

    fn proposal(paragraphs: &[Paragraph], language: Language) -> Proposal {
        let asked = named(requirements(POSTING));
        propose(&profile(), POSTING, &asked, paragraphs, language)
    }

    #[test]
    fn each_fact_answers_another_requirement() {
        let facts = proposal(&[], Language::Es).facts;
        // Excel is a skill, which says nothing in a letter.
        assert_eq!(facts, ["f3", "f2", "f4"]);
    }

    #[test]
    fn a_letter_has_no_words_in_another_language() {
        let paragraphs = [paragraph("p1", Place::Opening, Language::Es, "Sirvo mesas")];
        let found = proposal(&paragraphs, Language::En);
        assert_eq!(found.facts, ["f2"]);
        assert!(found.paragraphs.is_empty());
    }

    #[test]
    fn the_closest_paragraph_of_each_place_wins() {
        let paragraphs = [
            paragraph("p1", Place::Opening, Language::Es, "Hago el corte de caja"),
            paragraph("p2", Place::Opening, Language::Es, "Cuido jardines"),
            paragraph("p3", Place::Closing, Language::Es, "Quedo a sus órdenes"),
            paragraph("p4", Place::Closing, Language::Es, "Gracias por su tiempo"),
        ];
        let found = proposal(&paragraphs, Language::Es).paragraphs;
        let wanted = [(Place::Opening, "p1"), (Place::Closing, "p4")];
        let wanted = wanted.map(|(place, id)| (place, id.to_owned()));
        assert_eq!(found, BTreeMap::from(wanted));
    }

    #[test]
    fn a_letter_never_answers_the_age_of_the_person() {
        let posting = "Requisitos\n- Edad de 18 a 35 años";
        let mut asked = named(requirements(posting));
        assert_eq!(asked[0].requirement.condition, Some(Condition::Age));
        asked[0].answers = Some(["f1".to_owned()].into());
        let found = propose(&profile(), posting, &asked, &[], Language::Es);
        assert!(found.facts.is_empty());
    }
}
