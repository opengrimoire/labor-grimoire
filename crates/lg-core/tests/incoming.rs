//! How a file comes into a profile: new things are drafts, known things stay as they are, and differences are questions.

use lg_core::change::{Change, ChangeError, LONGEST_TEXT, MOST_THINGS};
use lg_core::dossier::{Detail, Difference, Dossier, Matter};
use lg_core::incoming::{Incoming, IncomingDetail, IncomingEntry, IncomingFact, Passage};
use lg_core::language::Language;
use lg_core::profile::{End, EntryKind, FactKind, Level, Origin, State};

fn fact(text: &str, line: usize) -> IncomingFact {
    IncomingFact {
        kind: FactKind::Statement,
        text: text.to_owned(),
        lines: vec![line],
    }
}

fn speaks(text: &str, level: Option<Level>) -> IncomingFact {
    IncomingFact {
        kind: FactKind::Language {
            language: "en".to_owned(),
            level,
        },
        text: text.to_owned(),
        lines: vec![0],
    }
}

fn job(organization: &str, role: &str, start: &str, end: &str, line: usize) -> IncomingEntry {
    let date = |text: &str| text.parse().expect("a date");
    IncomingEntry {
        kind: EntryKind::Job,
        organization: organization.to_owned(),
        role: role.to_owned(),
        place: String::new(),
        start: (!start.is_empty()).then(|| date(start)),
        end: if end.is_empty() {
            End::Unknown
        } else {
            End::On(date(end))
        },
        facts: Vec::new(),
        lines: vec![line],
        unsure_names: false,
    }
}

fn file(language: Language, lines: &[&str]) -> Incoming {
    Incoming {
        language,
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        details: Vec::new(),
        introductions: Vec::new(),
        entries: Vec::new(),
        facts: Vec::new(),
        unplaced: Vec::new(),
    }
}

/// A CV in Spanish with two jobs.
fn spanish() -> Incoming {
    let mut cv = file(
        Language::Es,
        &[
            "Lucía Ferrer, lucia@example.com",
            "Recepcionista de hotel con seis años de experiencia.",
            "Recepcionista, Hotel Mirador, 2021-03 a 2024-06",
            "Atendí a 60 huéspedes al día",
            "Cajera, Tienda Roble, 2018-01 a 2021-02",
            "Inglés B1",
            "Disponibilidad inmediata",
        ],
    );
    cv.details = vec![IncomingDetail {
        detail: Detail::Email,
        text: "lucia@example.com".to_owned(),
        lines: vec![0],
    }];
    cv.introductions = vec![Passage {
        text: "Recepcionista de hotel con seis años de experiencia.".to_owned(),
        lines: vec![1],
    }];
    let mut hotel = job("Hotel Mirador", "Recepcionista", "2021-03", "2024-06", 2);
    hotel.facts = vec![fact("Atendí a 60 huéspedes al día", 3)];
    cv.entries = vec![
        hotel,
        job("Tienda Roble", "Cajera", "2018-01", "2021-02", 4),
    ];
    cv.facts = vec![IncomingFact {
        lines: vec![5],
        ..speaks("Inglés B1", Some(Level::B1))
    }];
    cv.unplaced = vec![Passage {
        text: "Disponibilidad inmediata".to_owned(),
        lines: vec![6],
    }];
    cv
}

fn receive(dossier: &Dossier, review: &str, incoming: &Incoming) -> Dossier {
    dossier
        .received(review, "cv.pdf", incoming)
        .expect("a file within the limits")
        .expect("something new")
}

fn differences(dossier: &Dossier) -> Vec<&Difference> {
    dossier
        .reviews
        .iter()
        .flat_map(|review| &review.open)
        .filter_map(|open| match &open.matter {
            Matter::Differs { difference, .. } => Some(difference),
            _ => None,
        })
        .collect()
}

#[test]
fn a_file_becomes_drafts_that_know_their_lines() {
    let dossier = receive(&Dossier::default(), "r1", &spanish());
    let profile = &dossier.profile;
    assert_eq!(profile.confirmed().entries.len(), 0);
    let hotel = &profile.entries[0];
    assert_eq!(hotel.state, State::Draft);
    assert_eq!(
        hotel.origin,
        Origin::File {
            name: "cv.pdf".to_owned(),
            words: "Recepcionista, Hotel Mirador, 2021-03 a 2024-06".to_owned(),
        }
    );
    let review = &dossier.reviews[0];
    assert_eq!(review.sources[&hotel.id], [2]);
    assert_eq!(review.sources[&hotel.facts[0].id], [3]);
    assert_eq!(review.sources[&profile.introductions[0].id], [1]);
    // The email waits for the person.
    assert_eq!(profile.person.email, "");
    let open: Vec<&Matter> = review.open.iter().map(|open| &open.matter).collect();
    assert_eq!(
        open,
        [
            &Matter::Detail {
                detail: Detail::Email,
                text: "lucia@example.com".to_owned(),
            },
            &Matter::Unplaced {
                text: "Disponibilidad inmediata".to_owned(),
            },
        ]
    );
}

#[test]
fn the_same_file_twice_adds_nothing() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    assert_eq!(first.received("r2", "cv.pdf", &spanish()), Ok(None));

    // Also after the person corrected and confirmed what came in.
    let matters: Vec<String> = first.reviews[0]
        .open
        .iter()
        .map(|open| open.id.clone())
        .collect();
    let hotel = first.profile.entries[0].id.clone();
    let reviewed = first
        .changed(&[
            Change::Accept {
                review: "r1".to_owned(),
                matter: matters[0].clone(),
            },
            Change::Place {
                review: "r1".to_owned(),
                matter: matters[1].clone(),
                id: "f1".to_owned(),
                entry: None,
                fact: FactKind::Statement,
            },
            Change::WriteOrganization {
                id: hotel.clone(),
                text: "Hotel Mirador del Mar".to_owned(),
            },
            Change::WriteWords {
                id: first.profile.entries[0].facts[0].id.clone(),
                language: Language::Es,
                text: "Atendí a 80 huéspedes al día".to_owned(),
            },
            Change::Confirm { ids: vec![hotel] },
            Change::EndReview {
                review: "r1".to_owned(),
            },
        ])
        .expect("valid changes");
    assert_eq!(reviewed.received("r2", "cv.pdf", &spanish()), Ok(None));
}

#[test]
fn a_cv_in_the_other_language_adds_wordings_and_no_second_job() {
    let mut english = file(
        Language::En,
        &[
            "Receptionist, Hotel Mirador, March 2021 to June 2024",
            "Upper intermediate English",
        ],
    );
    english.entries = vec![job(
        "Hotel Mirador",
        "Receptionist",
        "2021-03",
        "2024-06",
        0,
    )];
    english.facts = vec![speaks("Upper intermediate English", None)];
    let first = receive(&Dossier::default(), "r1", &spanish());
    let both = receive(&first, "r2", &english);
    assert_eq!(both.profile.entries.len(), 2);
    assert_eq!(both.profile.facts.len(), 1);
    assert_eq!(
        differences(&both),
        [
            &Difference::Role {
                language: Language::En,
                text: "Receptionist".to_owned(),
            },
            &Difference::Words {
                language: Language::En,
                text: "Upper intermediate English".to_owned(),
            },
        ]
    );

    let accepted: Vec<Change> = both.reviews[1]
        .open
        .iter()
        .map(|open| Change::Accept {
            review: "r2".to_owned(),
            matter: open.id.clone(),
        })
        .collect();
    let done = both.changed(&accepted).expect("two wordings");
    let role = &done.profile.entries[0].role;
    assert_eq!(role.get(Language::Es), Some("Recepcionista"));
    assert_eq!(role.get(Language::En), Some("Receptionist"));
}

#[test]
fn a_newer_cv_adds_its_new_job_above_the_known_one() {
    let mut newer = file(
        Language::Es,
        &["Gerente, Hotel Sol", "Recepcionista, Hotel Mirador"],
    );
    newer.entries = vec![
        job("Hotel Sol", "Gerente", "2024-07", "", 0),
        job("Hotel Mirador", "Recepcionista", "2021-03", "2024-06", 1),
    ];
    let first = receive(&Dossier::default(), "r1", &spanish());
    let dossier = receive(&first, "r2", &newer);
    let order: Vec<&str> = dossier
        .profile
        .entries
        .iter()
        .map(|entry| entry.organization.as_str())
        .collect();
    assert_eq!(order, ["Hotel Sol", "Hotel Mirador", "Tienda Roble"]);
    assert!(differences(&dossier).is_empty());
}

#[test]
fn a_promotion_and_a_return_are_other_jobs() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    for other in [
        job("Hotel Mirador", "Gerente", "2024-07", "2025-01", 0),
        job("Hotel Mirador", "Recepcionista", "2025-02", "2025-08", 0),
        job("Hotel Sol", "Recepcionista", "2021-03", "2024-06", 0),
    ] {
        let mut cv = file(Language::Es, &["Otro trabajo"]);
        cv.entries = vec![other];
        let dossier = receive(&first, "r2", &cv);
        assert_eq!(dossier.profile.entries.len(), 3);
        assert!(differences(&dossier).is_empty());
    }
}

#[test]
fn a_file_only_asks_when_it_says_more_or_something_else() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    let again = |start: &str, end: &str, place: &str| {
        let mut cv = file(Language::Es, &["Recepcionista en Hotel Mirador"]);
        let mut entry = job("HOTEL MIRADOR", "recepcionista.", start, end, 0);
        place.clone_into(&mut entry.place);
        cv.entries = vec![entry];
        first.received("r2", "otro.pdf", &cv).expect("a small file")
    };
    assert_eq!(again("2021", "2024", ""), None, "a year says less");
    assert_eq!(again("", "", ""), None, "no date says nothing");

    let moved = again("2021-04", "2024-06", "Mérida").expect("two differences");
    assert_eq!(moved.profile.entries, first.profile.entries);
    assert_eq!(
        differences(&moved),
        [
            &Difference::Dates {
                start: Some("2021-04".parse().expect("a date")),
                end: End::Unknown,
            },
            &Difference::Place {
                text: "Mérida".to_owned(),
            },
        ]
    );
}

#[test]
fn another_level_of_a_language_is_a_question() {
    let mut cv = file(Language::Es, &["Inglés B2"]);
    cv.facts = vec![speaks("Inglés B2", Some(Level::B2))];
    let first = receive(&Dossier::default(), "r1", &spanish());
    let dossier = receive(&first, "r2", &cv);
    assert_eq!(dossier.profile, first.profile);
    assert_eq!(
        differences(&dossier),
        [&Difference::Level { level: Level::B2 }]
    );
    let accepted = dossier
        .changed(&[Change::Accept {
            review: "r2".to_owned(),
            matter: dossier.reviews[1].open[0].id.clone(),
        }])
        .expect("a level");
    assert_eq!(
        accepted.profile.facts[0].kind,
        FactKind::Language {
            language: "en".to_owned(),
            level: Some(Level::B2),
        }
    );
}

#[test]
fn the_level_that_a_language_did_not_have_is_a_question() {
    let mut plain = file(Language::Es, &["Inglés"]);
    plain.facts = vec![speaks("Inglés", None)];
    let first = receive(&Dossier::default(), "r1", &plain);
    plain.facts = vec![speaks("Inglés", Some(Level::C1))];
    let dossier = receive(&first, "r2", &plain);
    assert_eq!(
        differences(&dossier),
        [&Difference::Level { level: Level::C1 }]
    );
}

fn certificate(organization: &str, date: Option<&str>) -> Incoming {
    let mut cv = file(Language::Es, &["Primeros auxilios"]);
    cv.facts = vec![IncomingFact {
        kind: FactKind::Certificate {
            organization: organization.to_owned(),
            date: date.map(|date| date.parse().expect("a date")),
        },
        ..fact("Primeros auxilios", 0)
    }];
    cv
}

#[test]
fn who_gave_a_certificate_and_when_are_questions() {
    let first = receive(&Dossier::default(), "r1", &certificate("", None));
    let told = certificate("Cruz Roja", Some("2023-03"));
    let dossier = receive(&first, "r2", &told);
    assert_eq!(dossier.profile, first.profile);
    let matter = dossier.reviews[1].open[0].id.clone();
    let accepted = dossier
        .changed(&[Change::Accept {
            review: "r2".to_owned(),
            matter,
        }])
        .expect("a certificate");
    assert_eq!(accepted.profile.facts[0].kind, told.facts[0].kind);

    let again = |cv: &Incoming| {
        accepted
            .received("r3", "otro.pdf", cv)
            .expect("a small file")
    };
    assert_eq!(again(&certificate("CRUZ ROJA", Some("2023"))), None);
    let newer = again(&certificate("Cruz Roja", Some("2025-03"))).expect("another date");
    assert_eq!(
        differences(&newer),
        [&Difference::Certificate {
            organization: String::new(),
            date: Some("2025-03".parse().expect("a date")),
        }]
    );
}

#[test]
fn a_skill_and_its_certificate_are_two_facts() {
    let mut skill = file(Language::Es, &["Primeros auxilios"]);
    skill.facts = vec![IncomingFact {
        kind: FactKind::Skill,
        ..fact("Primeros auxilios", 0)
    }];
    let mut both = certificate("Cruz Roja", None);
    both.facts.push(skill.facts[0].clone());
    let dossier = receive(&Dossier::default(), "r1", &both);
    assert_eq!(dossier.profile.facts.len(), 2);
    assert_eq!(dossier.received("r2", "cv.pdf", &both), Ok(None));
    assert_eq!(dossier.received("r2", "cv.pdf", &skill), Ok(None));
}

#[test]
fn an_accepted_date_keeps_the_other_one_that_the_person_wrote() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    let mut cv = file(Language::Es, &["Recepcionista en Hotel Mirador"]);
    let mut entry = job("Hotel Mirador", "Recepcionista", "2021-03", "", 0);
    entry.end = End::Current;
    cv.entries = vec![entry];
    let dossier = receive(&first, "r2", &cv);
    let id = dossier.profile.entries[0].id.clone();
    let start = "2019-01".parse().ok();
    let done = dossier
        .changed(&[
            Change::WriteDates {
                id,
                start,
                end: End::On("2024-06".parse().expect("a date")),
            },
            Change::Accept {
                review: "r2".to_owned(),
                matter: dossier.reviews[1].open[0].id.clone(),
            },
        ])
        .expect("valid changes");
    let hotel = &done.profile.entries[0];
    assert_eq!((hotel.start, hotel.end), (start, End::Current));
}

#[test]
fn names_that_nothing_proves_match_in_both_orders() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    let mut cv = file(Language::Es, &["Hotel Mirador | Recepcionista"]);
    let mut entry = job("Recepcionista", "Hotel Mirador", "2021-03", "2024-06", 0);
    entry.unsure_names = true;
    cv.entries = vec![entry];
    assert_eq!(first.received("r2", "otro.pdf", &cv), Ok(None));

    let alone = receive(&Dossier::default(), "r1", &cv);
    assert_eq!(
        alone.reviews[0].unsure_names,
        [alone.profile.entries[0].id.clone()]
    );
}

#[test]
fn a_text_that_is_too_long_does_not_reject_the_file() {
    let long = "palabra ".repeat(LONGEST_TEXT / 4);
    let mut cv = spanish();
    cv.entries[0].facts.push(fact(&long, 3));
    let dossier = receive(&Dossier::default(), "r1", &cv);
    assert_eq!(dossier.profile.entries[0].facts.len(), 1);
    let kept: Vec<&str> = dossier.reviews[0]
        .open
        .iter()
        .filter_map(|open| match &open.matter {
            Matter::Unplaced { text } if text.starts_with("palabra") => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(kept.iter().all(|text| text.chars().count() <= LONGEST_TEXT));
    let words: usize = kept.iter().map(|text| text.split(' ').count()).sum();
    assert_eq!(words, LONGEST_TEXT / 4, "no word is lost or cut");
}

#[test]
fn a_file_with_too_much_or_with_lines_that_do_not_exist_is_refused() {
    let mut cv = file(Language::Es, &["Una línea"]);
    cv.facts = (0..=MOST_THINGS)
        .map(|number| fact(&format!("Dato {number}"), 0))
        .collect();
    let empty = Dossier::default();
    assert_eq!(empty.received("r1", "", &cv), Err(ChangeError::TooMany));

    cv.facts = vec![fact("Dato", 1)];
    assert_eq!(empty.received("r1", "", &cv), Err(ChangeError::Unfit));
}

/// The same lines, where the shop is the second fact of the hotel and nothing is left without a place.
fn read_again() -> Incoming {
    let mut cv = spanish();
    cv.details = Vec::new();
    cv.entries.pop();
    cv.entries[0]
        .facts
        .push(fact("Cajera, Tienda Roble, 2018-01 a 2021-02", 4));
    cv.unplaced = Vec::new();
    cv
}

#[test]
fn another_reading_takes_the_place_of_the_drafts_and_leaves_what_the_person_confirmed() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    let fact = first.profile.entries[0].facts[0].id.clone();
    let confirmed = first
        .changed(&[Change::Confirm {
            ids: vec![fact.clone()],
        }])
        .expect("a fact");
    let next = confirmed
        .rearranged("r1", "r2", &read_again())
        .expect("the same lines");
    assert_eq!(next.profile.entries.len(), 1);
    let hotel = &next.profile.entries[0];
    assert_eq!(hotel.facts[0].id, fact);
    assert_eq!(hotel.facts[0].state, State::Confirmed);
    assert_eq!(hotel.facts.len(), 2);
    assert_eq!(hotel.facts[1].state, State::Draft);
    let [review] = next.reviews.as_slice() else {
        panic!("one review");
    };
    assert_eq!(review.id, "r2");
    assert_eq!(review.name, "cv.pdf");
    // Only the email still waits.
    let [open] = review.open.as_slice() else {
        panic!("one question");
    };
    assert!(matches!(open.matter, Matter::Detail { .. }));
}

#[test]
fn another_reading_does_not_take_what_another_file_also_says() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    let mut both = spanish();
    both.lines.push("Manejo de reservas".to_owned());
    both.facts.push(fact("Manejo de reservas", 7));
    let both = receive(&first, "r2", &both);
    let empty = file(
        Language::Es,
        &spanish()
            .lines
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    let next = both.rearranged("r1", "r3", &empty).expect("the same lines");
    assert_eq!(next.profile.entries, both.profile.entries);
}

#[test]
fn another_reading_has_to_be_of_the_same_lines() {
    let first = receive(&Dossier::default(), "r1", &spanish());
    let mut other = spanish();
    other.lines[6] = "Otra línea".to_owned();
    assert_eq!(
        first.rearranged("r1", "r2", &other),
        Err(ChangeError::Unfit)
    );
    assert_eq!(
        first.rearranged("r9", "r2", &spanish()),
        Err(ChangeError::Unknown("r9".to_owned()))
    );
}
