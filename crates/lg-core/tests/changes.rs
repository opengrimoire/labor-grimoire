//! What a person can do with a profile, change by change.

use lg_core::change::{Change, ChangeError, LONGEST_TEXT};
use lg_core::dossier::{Detail, Difference, Dossier, Matter, OpenMatter, Review};
use lg_core::language::{Language, Words};
use lg_core::profile::{
    End, Entry, EntryKind, Fact, FactKind, Level, Link, Origin, Profile, State,
};

fn origin(words: &str) -> Origin {
    Origin::File {
        name: "cv.pdf".to_owned(),
        words: words.to_owned(),
    }
}

fn draft_fact(id: &str, text: &str) -> Fact {
    Fact {
        id: id.to_owned(),
        kind: FactKind::Statement,
        words: Words::one(Language::Es, text),
        starred: false,
        state: State::Draft,
        origin: origin(text),
    }
}

fn open(id: &str, matter: Matter) -> OpenMatter {
    OpenMatter {
        id: id.to_owned(),
        matter,
        lines: vec![0],
    }
}

/// A profile with one entry that was read from a file, where the organization and the role are in the wrong place.
fn imported() -> Dossier {
    Dossier {
        profile: Profile {
            entries: vec![Entry {
                id: "e1".to_owned(),
                kind: EntryKind::Job,
                organization: "Recepcionista".to_owned(),
                role: Words::one(Language::Es, "Hotel Mirador"),
                place: String::new(),
                start: Some("2021-03".parse().expect("a date")),
                end: End::Unknown,
                facts: vec![
                    draft_fact("f1", "Atendí a 60 huéspedes al día"),
                    draft_fact("f2", "Cerré la caja cada noche"),
                ],
                state: State::Draft,
                origin: origin("Recepcionista, Hotel Mirador"),
            }],
            ..Profile::default()
        },
        reviews: vec![Review {
            id: "r1".to_owned(),
            name: "cv.pdf".to_owned(),
            language: Language::Es,
            lines: vec!["Recepcionista, Hotel Mirador".to_owned()],
            sources: [
                ("e1".to_owned(), vec![0]),
                ("f1".to_owned(), vec![1]),
                ("f2".to_owned(), vec![2]),
            ]
            .into(),
            unsure_names: vec!["e1".to_owned()],
            open: vec![
                open(
                    "m1",
                    Matter::Detail {
                        detail: Detail::Email,
                        text: "lucia@example.com".to_owned(),
                    },
                ),
                open(
                    "m2",
                    Matter::Unplaced {
                        text: "Licencia de conducir tipo B".to_owned(),
                    },
                ),
                open(
                    "m3",
                    Matter::Differs {
                        of: "e1".to_owned(),
                        difference: Difference::Place {
                            text: "Mérida, Yucatán".to_owned(),
                        },
                    },
                ),
            ],
        }],
    }
}

fn id(text: &str) -> String {
    text.to_owned()
}

#[test]
fn a_person_writes_a_profile_without_a_file() {
    let dossier = Dossier::default()
        .changed(&[
            Change::WriteDetail {
                detail: Detail::Name,
                text: "  Lucía Ferrer ".to_owned(),
            },
            Change::Links {
                links: vec![Link {
                    label: "Portafolio".to_owned(),
                    url: "https://example.com".to_owned(),
                }],
            },
            Change::Languages {
                languages: vec![Language::Es, Language::En, Language::Es],
            },
            Change::AddEntry {
                id: id("e1"),
                kind: EntryKind::Job,
                at: 9,
            },
            Change::WriteOrganization {
                id: id("e1"),
                text: "Hotel Mirador".to_owned(),
            },
            Change::WriteRole {
                id: id("e1"),
                language: Language::Es,
                text: "Recepcionista".to_owned(),
            },
            Change::AddFact {
                id: id("f1"),
                entry: Some(id("e1")),
                fact: FactKind::Statement,
                language: Language::Es,
                text: "Cerré la caja cada noche".to_owned(),
                at: 0,
            },
            Change::AddFact {
                id: id("l1"),
                entry: None,
                fact: FactKind::Language {
                    language: "en".to_owned(),
                    level: Some(Level::B1),
                },
                language: Language::Es,
                text: "Inglés".to_owned(),
                at: 0,
            },
        ])
        .expect("valid changes");
    let profile = &dossier.profile;
    assert_eq!(profile.person.name, "Lucía Ferrer");
    assert_eq!(profile.languages, [Language::Es, Language::En]);
    assert_eq!(profile.entries[0].organization, "Hotel Mirador");
    assert_eq!(profile.entries[0].facts[0].origin, Origin::Typed);
    assert!(
        profile
            .all_facts()
            .all(|(_, fact)| fact.state == State::Confirmed)
    );
}

#[test]
fn a_list_of_changes_happens_whole_or_not_at_all() {
    let before = imported();
    let result = before.changed(&[
        Change::Remove {
            ids: vec![id("f1")],
        },
        Change::Star {
            id: id("f1"),
            starred: true,
        },
    ]);
    assert_eq!(result, Err(ChangeError::Unknown(id("f1"))));
    assert_eq!(before, imported());
}

#[test]
fn a_draft_is_confirmed_alone_or_with_its_entry() {
    let one = imported()
        .changed(&[Change::Confirm {
            ids: vec![id("f1")],
        }])
        .expect("a fact");
    let entry = &one.profile.entries[0];
    assert_eq!(entry.state, State::Draft);
    assert_eq!(entry.facts[0].state, State::Confirmed);
    assert_eq!(entry.facts[1].state, State::Draft);
    assert_eq!(one.profile.confirmed().entries.len(), 0);

    let all = imported()
        .changed(&[Change::Confirm {
            ids: vec![id("e1")],
        }])
        .expect("an entry");
    assert_eq!(all.profile.confirmed().entries[0].facts.len(), 2);
    assert!(all.reviews[0].unsure_names.is_empty());
    // A contact detail has its own question.
    assert_eq!(all.profile.person.email, "");
}

#[test]
fn what_the_person_writes_is_confirmed_and_an_empty_text_disappears() {
    let write = |text: &str| Change::WriteWords {
        id: id("f1"),
        language: Language::Es,
        text: text.to_owned(),
    };
    let written = imported()
        .changed(&[write("Atendí a 80 huéspedes al día")])
        .expect("a wording");
    let fact = written.profile.fact("f1").expect("the fact");
    assert_eq!(fact.state, State::Confirmed);
    assert_eq!(fact.origin, origin("Atendí a 60 huéspedes al día"));

    let emptied = imported().changed(&[write(" ")]).expect("no wording");
    let other = Change::WriteWords {
        id: id("f1"),
        language: Language::En,
        text: String::new(),
    };
    let same = imported().changed(&[other]).expect("nothing to write");
    assert_eq!(same, imported());
    assert_eq!(emptied.profile.fact("f1"), None);
    assert!(!emptied.reviews[0].sources.contains_key("f1"));
}

#[test]
fn names_in_the_wrong_place_are_exchanged() {
    let swap = Change::SwapNames {
        entries: vec![id("e1")],
    };
    let dossier = imported()
        .changed(std::slice::from_ref(&swap))
        .expect("an entry");
    let entry = &dossier.profile.entries[0];
    assert_eq!(entry.organization, "Hotel Mirador");
    assert_eq!(entry.role.get(Language::Es), Some("Recepcionista"));
    assert!(dossier.reviews[0].unsure_names.is_empty());

    // With a role in two languages, one of the texts would be lost.
    let english = Change::WriteRole {
        id: id("e1"),
        language: Language::En,
        text: "Receptionist".to_owned(),
    };
    assert_eq!(dossier.changed(&[english, swap]), Err(ChangeError::Unfit));
}

#[test]
fn what_a_file_says_waits_for_the_person() {
    let accept = |matter: &str| Change::Accept {
        review: id("r1"),
        matter: id(matter),
    };
    let dossier = imported()
        .changed(&[
            accept("m1"),
            accept("m3"),
            Change::Place {
                review: id("r1"),
                matter: id("m2"),
                id: id("f3"),
                entry: None,
                fact: FactKind::License,
            },
        ])
        .expect("three matters");
    assert_eq!(dossier.profile.person.email, "lucia@example.com");
    assert_eq!(dossier.profile.entries[0].place, "Mérida, Yucatán");
    assert_eq!(dossier.profile.facts[0].kind, FactKind::License);
    assert_eq!(dossier.reviews[0].sources["f3"], [0]);
    assert!(dossier.reviews[0].open.is_empty());

    assert_eq!(
        imported().changed(&[accept("m2")]),
        Err(ChangeError::Unfit),
        "a text without a place needs one"
    );
    let left = imported()
        .changed(&[Change::Dismiss {
            review: id("r1"),
            matters: vec![id("m1"), id("m3")],
        }])
        .expect("two matters");
    assert_eq!(left.profile, imported().profile);
    assert_eq!(left.reviews[0].open.len(), 1);
}

#[test]
fn a_review_forgets_what_the_person_removed() {
    let dossier = imported()
        .changed(&[Change::Remove {
            ids: vec![id("e1")],
        }])
        .expect("an entry");
    let review = &dossier.reviews[0];
    assert!(review.sources.is_empty());
    assert!(review.unsure_names.is_empty());
    assert_eq!(review.open.len(), 2);
}

#[test]
fn two_things_that_say_the_same_in_two_languages_become_one() {
    let mut dossier = imported();
    let mut english = draft_fact("f3", "");
    english.words = Words::one(Language::En, "Closed the register every night");
    english.starred = true;
    dossier.profile.entries[0].facts.push(english);
    dossier.reviews[0].sources.insert(id("f3"), vec![7]);
    let join = |id: &str, other: &str| Change::Join {
        id: id.to_owned(),
        other: other.to_owned(),
    };

    let joined = dossier.changed(&[join("f2", "f3")]).expect("one fact");
    let facts = &joined.profile.entries[0].facts;
    assert_eq!(facts.len(), 2);
    let fact = joined.profile.fact("f2").expect("the first one");
    assert_eq!(fact.words.es.as_deref(), Some("Cerré la caja cada noche"));
    assert_eq!(
        fact.words.en.as_deref(),
        Some("Closed the register every night")
    );
    assert_eq!((fact.state, fact.starred), (State::Confirmed, true));
    assert_eq!(joined.reviews[0].sources["f2"], [2, 7]);
    assert!(!joined.reviews[0].sources.contains_key("f3"));

    // No text is lost, and only things of one list and one kind can be the same.
    for (one, other) in [("f1", "f2"), ("f2", "f2"), ("e1", "e1"), ("e1", "f3")] {
        assert!(
            dossier.changed(&[join(one, other)]).is_err(),
            "{one} {other}"
        );
    }
    let skill = Change::FactKind {
        id: id("f3"),
        fact: FactKind::Skill,
    };
    assert_eq!(
        dossier.changed(&[skill, join("f2", "f3")]),
        Err(ChangeError::Unfit)
    );
}

#[test]
fn an_entry_takes_the_facts_and_the_questions_of_the_one_in_the_other_language() {
    let mut dossier = imported();
    let mut english = dossier.profile.entries[0].clone();
    english.id = id("e2");
    english.role = Words::one(Language::En, "Receptionist");
    english.place = "Mérida".to_owned();
    english.facts = vec![draft_fact("f3", "Closed the register")];
    dossier.profile.entries.insert(0, english);
    let joined = dossier
        .changed(&[Change::Join {
            id: id("e2"),
            other: id("e1"),
        }])
        .expect("one entry");
    let [entry] = &joined.profile.entries[..] else {
        panic!("one entry");
    };
    assert_eq!(entry.id, "e2");
    assert_eq!(entry.place, "Mérida");
    assert_eq!(entry.role.iter().count(), 2);
    let facts: Vec<&str> = entry.facts.iter().map(|fact| fact.id.as_str()).collect();
    assert_eq!(facts, ["f3", "f1", "f2"]);
    assert_eq!(entry.state, State::Draft);
    assert!(
        joined.reviews[0]
            .open
            .iter()
            .any(|open| matches!(&open.matter, Matter::Differs { of, .. } if of == "e2"))
    );
}

#[test]
fn a_fact_moves_inside_an_entry_and_out_of_it() {
    let moved = imported()
        .changed(&[Change::MoveFact {
            id: id("f1"),
            entry: Some(id("e1")),
            at: 1,
        }])
        .expect("the same entry");
    let order: Vec<&str> = moved
        .profile
        .all_facts()
        .map(|(_, fact)| fact.id.as_str())
        .collect();
    assert_eq!(order, ["f2", "f1"]);
    let out = imported()
        .changed(&[Change::MoveFact {
            id: id("f1"),
            entry: None,
            at: 0,
        }])
        .expect("the person");
    assert_eq!(out.profile.facts[0].id, "f1");
}

#[test]
fn a_name_that_is_not_free_and_a_text_that_is_too_long_are_refused() {
    let add = |id: &str, text: &str| Change::AddFact {
        id: id.to_owned(),
        entry: None,
        fact: FactKind::Skill,
        language: Language::Es,
        text: text.to_owned(),
        at: 0,
    };
    for name in ["f1", "e1", "", "a b", "../x"] {
        assert_eq!(
            imported().changed(&[add(name, "Excel")]),
            Err(ChangeError::Name(name.to_owned()))
        );
    }
    let long = "a".repeat(LONGEST_TEXT + 1);
    assert_eq!(
        imported().changed(&[add("f9", &long)]),
        Err(ChangeError::TooLong)
    );
    assert_eq!(
        imported().changed(&[add("f9", "  ")]),
        Err(ChangeError::Empty)
    );
}

#[test]
fn a_dossier_is_the_same_after_it_is_stored() {
    let text = serde_json::to_string(&imported()).expect("a text");
    let read: Dossier = serde_json::from_str(&text).expect("a dossier");
    assert_eq!(read, imported());
}
