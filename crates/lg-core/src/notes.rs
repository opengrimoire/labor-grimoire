//! Notes for the margin of the profile: gaps and doubts that only the person can solve. They say what is there, and
//! never what it is worth.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::Serialize;

use crate::language::{Language, Words};
use crate::profile::{End, Entry, EntryKind, Fact, FactKind, Id, Profile};
use crate::text::{comparable, words};

/// The most facts of one list that are compared with each other. A CV never has so many.
const MOST_COMPARED: usize = 200;
/// Shorter texts look the same only when they are the same, because one word can change all of what they say.
const LEAST_WORDS: usize = 4;
/// The part of all words that two longer texts have in common when they look the same: this number of five.
const SHARED_OF_FIVE: usize = 4;

/// One note about one thing of the profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    /// The entry, the fact or the introduction that the note stands beside.
    pub about: Id,
    /// What the note says.
    #[serde(flatten)]
    pub says: Says,
}

/// What a note says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "says", rename_all = "snake_case")]
pub enum Says {
    /// The entry has no date at all.
    NoDates,
    /// The entry has only its end.
    NoStart,
    /// The entry has only its start.
    NoEnd,
    /// The entry ends before it begins.
    Reversed,
    /// Things have a text only in the other language of the person.
    NoWords {
        /// The language without a text.
        language: Language,
        /// The things: facts, an introduction, or the entry itself for its position.
        of: Vec<Id>,
    },
    /// The fact says almost the same as an earlier one of the same list.
    LooksLike {
        /// The earlier fact.
        other: Id,
    },
}

impl Profile {
    /// The notes in the order of the profile.
    #[must_use]
    pub fn notes(&self) -> Vec<Note> {
        let mut notes = Vec::new();
        let missing = |things: &[(&Id, &Words)]| self.missing_words(things);
        for introduction in &self.introductions {
            notes.extend(missing(&[(&introduction.id, &introduction.words)]));
        }
        for entry in &self.entries {
            notes.extend(about_dates(entry));
            let role = (!entry.role.is_empty()).then_some((&entry.id, &entry.role));
            let things: Vec<_> = role
                .into_iter()
                .chain(in_each_language(&entry.facts))
                .collect();
            notes.extend(missing(&things));
            notes.extend(looks_like(&entry.facts));
        }
        notes.extend(missing(&in_each_language(&self.facts).collect::<Vec<_>>()));
        notes.extend(looks_like(&self.facts));
        notes
    }

    /// One note for each language that some of these things do not have, beside the first of all the things. A person who
    /// writes in one language has no such note.
    fn missing_words(&self, things: &[(&Id, &Words)]) -> Vec<Note> {
        let Some((first, _)) = things.first() else {
            return Vec::new();
        };
        if self.languages.len() < 2 {
            return Vec::new();
        }
        self.languages
            .iter()
            .filter_map(|language| {
                let of: Vec<Id> = things
                    .iter()
                    .filter(|(_, words)| words.get(*language).is_none())
                    .map(|(id, _)| (*id).clone())
                    .collect();
                (!of.is_empty()).then(|| Note {
                    about: (*first).clone(),
                    says: Says::NoWords {
                        language: *language,
                        of,
                    },
                })
            })
            .collect()
    }
}

/// The facts that need a text in each language. The name of a program or a certificate is often the same in all of them.
fn in_each_language(facts: &[Fact]) -> impl Iterator<Item = (&Id, &Words)> {
    facts
        .iter()
        .filter(|fact| matches!(fact.kind, FactKind::Statement | FactKind::Language { .. }))
        .map(|fact| (&fact.id, &fact.words))
}

fn about_dates(entry: &Entry) -> Option<Note> {
    // One date says enough about a study or a course, and a project often has none.
    let has_a_period = matches!(entry.kind, EntryKind::Job | EntryKind::Volunteer);
    // An entry that the person only began has nothing to date yet.
    let is_blank = entry.organization.trim().is_empty()
        && entry.role.is_empty()
        && entry.facts.iter().all(|fact| fact.words.is_empty());
    let says = match (entry.start, entry.end) {
        (None, End::Unknown) if is_blank => return None,
        (None, End::Unknown) if entry.kind != EntryKind::Project => Says::NoDates,
        (None, End::On(_) | End::Current) if has_a_period => Says::NoStart,
        (Some(_), End::Unknown) if has_a_period || entry.kind == EntryKind::Study => Says::NoEnd,
        (Some(start), End::On(end)) if start.order(end) == Ordering::Greater => Says::Reversed,
        _ => return None,
    };
    Some(Note {
        about: entry.id.clone(),
        says,
    })
}

/// A text as it is compared: the whole of it, and its different words.
struct Compared {
    whole: String,
    words: BTreeSet<String>,
}

impl Compared {
    fn new(text: &str) -> Self {
        Self {
            whole: comparable(text),
            words: words(text).into_iter().map(|word| word.plain).collect(),
        }
    }

    fn looks_like(&self, other: &Self) -> bool {
        if self.whole == other.whole {
            return true;
        }
        if self.words.len().min(other.words.len()) < LEAST_WORDS {
            return false;
        }
        let shared = self.words.intersection(&other.words).count();
        let all = self.words.len() + other.words.len() - shared;
        shared * 5 >= all * SHARED_OF_FIVE
    }
}

/// Notes for the facts of one list that look like an earlier one. The same words in two jobs are no doubt, because a
/// person can do the same in both.
fn looks_like(facts: &[Fact]) -> Vec<Note> {
    let compared: Vec<Vec<(Language, Compared)>> = facts
        .iter()
        .take(MOST_COMPARED)
        .map(|fact| {
            let texts = fact.words.iter();
            texts
                .map(|(language, text)| (language, Compared::new(text)))
                .collect()
        })
        .collect();
    let same = |one: &[(Language, Compared)], other: &[(Language, Compared)]| {
        one.iter().any(|(language, text)| {
            other
                .iter()
                .any(|(of, earlier)| of == language && text.looks_like(earlier))
        })
    };
    let kind = |at: usize| std::mem::discriminant(&facts[at].kind);
    (1..compared.len())
        .filter_map(|at| {
            let other = (0..at).find(|&earlier| {
                kind(at) == kind(earlier) && same(&compared[at], &compared[earlier])
            })?;
            Some(Note {
                about: facts[at].id.clone(),
                says: Says::LooksLike {
                    other: facts[other].id.clone(),
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(profile: &str) -> Vec<(String, Says)> {
        serde_json::from_str::<Profile>(profile)
            .expect("a profile")
            .notes()
            .into_iter()
            .map(|note| (note.about, note.says))
            .collect()
    }

    fn of_dates(kind: &str, start: &str, end: &str) -> Option<Says> {
        let found = notes(&format!(
            r#"{{"entries":[{{"id":"e1","kind":"{kind}","organization":"Hotel Sol","role":{{}},
                "start":{start},"end":{end}}}]}}"#
        ));
        assert!(found.len() < 2);
        found.into_iter().next().map(|(_, says)| says)
    }

    #[test]
    fn a_missing_date_has_a_note_only_where_a_reader_expects_it() {
        assert_eq!(of_dates("job", "null", "null"), Some(Says::NoDates));
        assert_eq!(of_dates("job", "null", "\"2024\""), Some(Says::NoStart));
        assert_eq!(of_dates("job", "\"2024\"", "null"), Some(Says::NoEnd));
        assert_eq!(of_dates("study", "\"2024\"", "null"), Some(Says::NoEnd));
        assert_eq!(of_dates("study", "null", "\"2024\""), None);
        assert_eq!(of_dates("course", "\"2024\"", "null"), None);
        assert_eq!(of_dates("project", "null", "null"), None);
    }

    #[test]
    fn an_entry_without_a_word_has_no_note_about_its_dates() {
        let blank = r#"{"entries":[{"id":"e1","kind":"job","organization":"","role":{},
            "start":null,"end":null}]}"#;
        assert!(notes(blank).is_empty());
    }

    #[test]
    fn dates_in_the_wrong_order_have_a_note() {
        assert_eq!(
            of_dates("job", "\"2024-05\"", "\"2023\""),
            Some(Says::Reversed)
        );
        assert_eq!(of_dates("job", "\"2024-05\"", "\"2024\""), None);
        assert_eq!(of_dates("job", "\"2024-05\"", "\"current\""), None);
    }

    const TWO_LANGUAGES: &str = r#"
        "entries": [{ "id": "e1", "kind": "project", "organization": "Huerto",
          "role": { "es": "Coordinación", "en": "Coordination" },
          "facts": [{ "id": "f1", "words": { "es": "Sembré" } },
                    { "id": "f2", "words": { "es": "Coseché", "en": "I harvested" } },
                    { "id": "f3", "words": { "es": "Vendí" } }] }],
        "facts": [{ "id": "s1", "kind": "skill", "words": { "es": "Excel" } }]"#;

    #[test]
    fn a_missing_wording_is_one_note_for_each_entry() {
        let found = notes(&format!(
            r#"{{ "languages": ["es", "en"], {TWO_LANGUAGES} }}"#
        ));
        let expected = Says::NoWords {
            language: Language::En,
            of: vec!["f1".to_owned(), "f3".to_owned()],
        };
        assert_eq!(found, [("e1".to_owned(), expected)]);
    }

    #[test]
    fn a_person_with_one_language_misses_no_wording() {
        assert_eq!(
            notes(&format!(r#"{{ "languages": ["es"], {TWO_LANGUAGES} }}"#)),
            []
        );
    }

    fn alike(kind: &str, one: &str, other: &str) -> bool {
        let found = notes(&format!(
            r#"{{"facts":[{{"id":"f1","kind":"{kind}","words":{{"es":"{one}"}}}},
                          {{"id":"f2","kind":"{kind}","words":{{"es":"{other}"}}}}]}}"#
        ));
        found
            == [(
                "f2".to_owned(),
                Says::LooksLike {
                    other: "f1".to_owned(),
                },
            )]
    }

    #[test]
    fn two_facts_look_the_same_when_almost_all_their_words_are_the_same() {
        assert!(alike(
            "statement",
            "Registré hasta 80 llegadas al día en temporada alta",
            "Registré hasta 90 llegadas al día en temporada alta."
        ));
        assert!(!alike(
            "statement",
            "Registré hasta 80 llegadas al día en temporada alta",
            "Registré las quejas de los huéspedes en temporada alta"
        ));
        assert!(alike("skill", "Excel", "excel"));
        assert!(!alike("skill", "Excel avanzado", "Excel básico"));
    }

    #[test]
    fn the_same_words_in_two_entries_are_no_doubt() {
        let entry = |id: &str, fact: &str| {
            format!(
                r#"{{"id":"{id}","kind":"project","organization":"{id}","role":{{}},
                    "facts":[{{"id":"{fact}","words":{{"es":"Atendí clientes en el mostrador"}}}}]}}"#
            )
        };
        let profile = format!(
            r#"{{"entries":[{},{}]}}"#,
            entry("e1", "f1"),
            entry("e2", "f2")
        );
        assert_eq!(notes(&profile), []);
    }
}
