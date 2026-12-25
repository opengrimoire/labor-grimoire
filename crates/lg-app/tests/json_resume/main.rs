//! A profile leaves the app as a JSON Resume and comes back. All people are invented.

#[path = "../common/mod.rs"]
mod common;
mod schema;

use std::collections::BTreeSet;

use common::{detail, details, empty_home, entry, fact, open, people, words};
use lg_app::App;
use lg_core::change::Change;
use lg_core::dossier::{Detail, Dossier, Matter};
use lg_core::language::Language;
use lg_core::profile::Profile;
use lg_import::{ImportError, bring, json_resume};
use serde_json::{Value, json};

/// Each thing of the profile in one line. The standard has a place for all of them.
fn things(profile: &Profile, language: Language) -> BTreeSet<String> {
    let introductions = profile
        .introductions
        .iter()
        .map(|text| format!("introduction: {}", words(&text.words, language)));
    let entries = profile.entries.iter().map(|item| entry(item, language));
    let facts = profile.facts.iter().map(|item| fact(item, language));
    introductions.chain(entries).chain(facts).collect()
}

/// A person whose facts have no field in the standard, or words that say something else.
fn unusual_person() -> Profile {
    serde_json::from_value(json!({
        "id": "unusual",
        "person": {
            "name": "Noa Ferrer", "email": "noa@example.com", "phone": "+52 55 5550 0142",
            "place": "San Pedro, Garza García, Nuevo León", "country": "MX",
            "links": [
                { "label": "Portfolio", "url": "example.org/noa" },
                { "label": "", "url": "https://example.net/noa/" }
            ]
        },
        "languages": ["en"],
        "introductions": [
            { "id": "i1", "direction": "kitchen", "words": { "en": "Cook with ten years in hotels." } },
            { "id": "i2", "direction": "teaching", "words": { "en": "Teacher of young cooks." } }
        ],
        "entries": [
            {
                "id": "e1", "kind": "job", "organization": "Hotel Mar", "role": { "en": "Cook" },
                "place": "Mérida", "start": "2020-02", "end": null,
                "facts": [
                    { "id": "f1", "words": { "en": "Cooked for 120 guests: breakfast, lunch and dinner" } },
                    { "id": "f2", "kind": "skill", "words": { "en": "Pastry" } }
                ]
            },
            {
                "id": "e2", "kind": "job", "organization": "Casa Lima", "role": { "en": "Helper" },
                "place": "", "start": null, "end": "current", "facts": []
            },
            {
                "id": "e3", "kind": "study", "organization": "Colegio Norte",
                "role": { "en": "Course of studies in food" }, "place": "Mérida, Yucatán",
                "start": "2010", "end": "2013-06-30",
                "facts": [
                    { "id": "f3", "words": { "en": "Wrote a thesis about corn" } },
                    { "id": "f4", "words": { "en": "Led a group of five" } }
                ]
            },
            {
                "id": "e4", "kind": "course", "organization": "Aula Sur",
                "role": { "en": "Food safety" }, "place": "", "start": "2015", "end": "2015", "facts": []
            },
            {
                "id": "e5", "kind": "project", "organization": "Street kitchen",
                "role": { "en": "Founder" }, "place": "Valladolid", "start": "2018", "end": "2019-01",
                "facts": []
            },
            {
                "id": "e6", "kind": "volunteer", "organization": "Comedor Luz", "role": {},
                "place": "", "start": null, "end": null, "facts": []
            }
        ],
        "facts": [
            { "id": "s1", "kind": "statement", "words": { "en": "Won the prize of the city in 2019" } },
            { "id": "s2", "kind": "skill", "words": { "en": "Menus: cost and design" } },
            { "id": "l1", "kind": "language", "language": "es", "level": "native", "words": { "en": "Spanish" } },
            { "id": "l2", "kind": "language", "language": "en", "level": "C1", "words": { "en": "English" } },
            { "id": "l3", "kind": "language", "language": "yua", "level": null, "words": { "en": "Maya" } },
            { "id": "k1", "kind": "license", "words": { "en": "Permit for boats" } },
            {
                "id": "c1", "kind": "certificate", "organization": "", "date": null,
                "words": { "en": "Driving license" }
            },
            {
                "id": "c2", "kind": "certificate", "organization": "Aula Sur", "date": "2024-05",
                "words": { "en": "Allergens" }
            }
        ]
    }))
    .expect("a valid profile")
}

#[tokio::test]
async fn every_profile_leaves_and_comes_back() {
    let schema = include_str!("../../../../fixtures/schemas/json-resume.json");
    let schema: Value = serde_json::from_str(schema).expect("the schema");
    let mut everybody = people();
    everybody.push(unusual_person());
    let mut problems = Vec::new();
    let mut count = 0;
    for person in everybody {
        let confirmed = person.confirmed();
        for language in &person.languages {
            let name = format!("{} {language:?}", person.id);
            let text = json_resume::write(&confirmed, *language).expect("a JSON Resume");
            let file: Value = serde_json::from_str(&text).expect("valid JSON");
            for problem in schema::problems(&schema, &file) {
                problems.push(format!("{name} is not valid at {problem}"));
            }

            let home = Dossier {
                profile: person.clone(),
                reviews: Vec::new(),
            };
            let incoming = bring(text.as_bytes()).expect("the same file");
            let again = home.received("again", "resume.json", &incoming);
            if let Some(again) = again.expect("a valid file") {
                problems.push(format!("{name} finds something new: {:?}", open(&again)));
            }

            let app = empty_home().await;
            let received = app.receive("resume.json", text.as_bytes()).await;
            let dossier = received.expect("the same file").view.dossier;
            let mut wanted = things(&confirmed, *language);
            wanted.extend(details(&confirmed));
            wanted.insert(detail(Detail::Country, &person.person.country));
            let mut found = things(&dossier.profile, *language);
            found.extend(open(&dossier));
            for thing in wanted.difference(&found) {
                problems.push(format!("{name} lost {thing}"));
            }
            for thing in found.difference(&wanted) {
                problems.push(format!("{name} found {thing}"));
            }
            count += 1;
        }
    }
    assert_eq!(count, 13);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Says yes to everything that waits.
async fn confirm_everything(app: &App) {
    let dossier = app.profile().await.dossier;
    let mut changes = Vec::new();
    for review in &dossier.reviews {
        for open in &review.open {
            if matches!(open.matter, Matter::Detail { .. }) {
                changes.push(Change::Accept {
                    review: review.id.clone(),
                    matter: open.id.clone(),
                });
            }
        }
    }
    let profile = &dossier.profile;
    let introductions = profile.introductions.iter().map(|text| &text.id);
    let entries = profile.entries.iter().map(|entry| &entry.id);
    let facts = profile.all_facts().map(|(_, fact)| &fact.id);
    changes.push(Change::Confirm {
        ids: introductions.chain(entries).chain(facts).cloned().collect(),
    });
    app.change(&changes, false).await.expect("a yes");
}

#[tokio::test]
async fn the_file_has_only_what_the_person_confirmed() {
    let person = unusual_person();
    let language = Language::En;
    let text = json_resume::write(&person.confirmed(), language).expect("a JSON Resume");
    let app = empty_home().await;
    app.receive("resume.json", text.as_bytes())
        .await
        .expect("a file");
    let drafts = app.json_resume(language).await.expect("a JSON Resume");
    assert!(!drafts.contains("Hotel Mar") && !drafts.contains("Noa"));

    confirm_everything(&app).await;
    let confirmed = app.json_resume(language).await.expect("a JSON Resume");
    let mut before: Value = serde_json::from_str(&text).expect("valid JSON");
    let after: Value = serde_json::from_str(&confirmed).expect("valid JSON");
    // A page that comes in a file has no name in the profile.
    for page in before["basics"]["profiles"]
        .as_array_mut()
        .expect("the pages")
    {
        page.as_object_mut().expect("a page").remove("network");
    }
    assert_eq!(before, after);

    let again = app.receive("resume.json", text.as_bytes()).await;
    assert!(again.expect("the same file").review.is_none());
}

#[test]
fn the_check_of_the_schema_finds_errors() {
    let schema = include_str!("../../../../fixtures/schemas/json-resume.json");
    let schema: Value = serde_json::from_str(schema).expect("the schema");
    let problems = |value: Value| schema::problems(&schema, &value).len();
    assert_eq!(problems(json!({ "basics": { "name": "Noa" } })), 0);
    for wrong in [
        json!({ "basics": [] }),
        json!({ "basics": { "email": "nobody" } }),
        json!({ "basics": { "url": "example.org" } }),
        json!({ "work": [{ "startDate": "2020-13" }] }),
        json!({ "work": [{ "endDate": "today" }] }),
        json!({ "work": [{ "location": 5 }] }),
        json!({ "work": [{ "highlights": [1] }] }),
        json!({ "work": [{ "skills": [false] }] }),
        json!({ "skills": { "name": "Pastry" } }),
    ] {
        assert_eq!(problems(wrong.clone()), 1, "{wrong}");
    }
    let unknown = json!({ "minLength": 3 });
    assert_eq!(schema::problems(&unknown, &json!("text")).len(), 1);
}

#[test]
fn a_file_of_another_program_keeps_every_text() {
    let file = json!({
        "$schema": "https://example.org/schema.json",
        "basics": {
            "name": "Noa Ferrer", "label": "Cook", "image": "data:image/png;base64,AAAA",
            "url": "https://example.org/noa",
            "location": { "address": "Calle 5", "city": "Mérida", "region": "Yucatán", "countryCode": "mx" },
            "profiles": [
                { "network": "Example", "username": "noa", "url": "https://example.org/noa/" },
                { "network": "Other", "username": "noa.f" }
            ]
        },
        "work": [
            {
                "company": "Hotel Mar", "position": "Cook", "startDate": "2020-02", "endDate": "",
                "location": { "city": "Mérida" }, "summary": "Cooked for guests.\n- Bought the food",
                "highlights": ["Trained 4 people", "Trained 4 people"], "skills": ["s-1", { "name": "Grill" }],
                "type": "full-time"
            },
            { "summary": "Two years at home with family" },
            "Kiosk in the market"
        ],
        "education": [
            {
                "institution": "Colegio Norte", "studyType": "Bachelor", "area": "Food", "startDate": "2010",
                "endDate": "some day", "score": "9.1", "courses": ["Bread"]
            }
        ],
        "awards": [{ "title": "City prize", "awarder": "Mérida", "date": "2019", "summary": "First place" }],
        "skills": [{ "id": "s-1", "name": "Pastry", "level": "Master", "keywords": ["Cakes", "Bread"] }],
        "languages": [
            { "language": "Spanish", "fluency": "Native speaker" },
            { "language": "Klingon", "fluency": "Basic" }
        ],
        "references": [{ "name": "Eli Prado", "reference": "Always on time" }],
        "extra": { "deep": [{ "note": "Likes the sea" }, 7] }
    });
    let found = bring(file.to_string().as_bytes()).expect("a JSON Resume");
    let text = |lines: &[usize]| -> Vec<&str> {
        lines
            .iter()
            .map(|line| found.lines[*line].as_str())
            .collect()
    };
    let entries: Vec<String> = found
        .entries
        .iter()
        .map(|entry| {
            let facts: Vec<&str> = entry.facts.iter().map(|fact| fact.text.as_str()).collect();
            format!(
                "{:?} {} | {} | {} | {:?} | {}",
                entry.kind,
                entry.organization,
                entry.role,
                entry.place,
                entry.end,
                facts.join(" / ")
            )
        })
        .collect();
    assert_eq!(
        entries,
        [
            "Job Hotel Mar | Cook | Mérida | Current | Cooked for guests. / Bought the food / Trained 4 people / Pastry / Grill",
            "Study Colegio Norte | Bachelor, Food |  | Unknown | Bread",
        ]
    );
    assert_eq!(
        text(&found.entries[0].lines),
        ["Cook · Hotel Mar · Mérida · 2020-02"]
    );
    let facts: Vec<&str> = found.facts.iter().map(|fact| fact.text.as_str()).collect();
    assert_eq!(
        facts,
        [
            "Pastry (Master)",
            "Cakes",
            "Bread",
            "Spanish (Native speaker)",
            "City prize, Mérida, 2019. First place",
        ]
    );
    let details: Vec<&str> = found.details.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(
        details,
        [
            "Noa Ferrer",
            "Mérida, Yucatán",
            "MX",
            "https://example.org/noa/"
        ]
    );
    let left: BTreeSet<&str> = found.unplaced.iter().map(|one| one.text.as_str()).collect();
    let wanted = [
        "location, address: Calle 5",
        "Other: noa.f",
        "label: Cook",
        "Hotel Mar, type: full-time",
        "work: Two years at home with family",
        "work: Kiosk in the market",
        "Colegio Norte: some day",
        "Colegio Norte, score: 9.1",
        "Klingon · Basic",
        "references: Eli Prado, Always on time",
        "extra: Likes the sea, 7",
    ];
    assert_eq!(left, BTreeSet::from(wanted));
}

#[test]
fn a_hostile_file_ends_in_an_error_or_in_plain_text() {
    assert_eq!(
        bring(b"{\"basics\": {\"name\": ").err(),
        Some(ImportError::Damaged)
    );
    assert_eq!(
        bring(b"{\"name\": \"a-package\"}").err(),
        Some(ImportError::Unsupported)
    );
    assert_eq!(
        bring(b"\xef\xbb\xbf { \"basics\": {} }").err(),
        Some(ImportError::NoText)
    );
    let deep = format!("{{\"basics\": {}", "[".repeat(100_000));
    assert_eq!(bring(deep.as_bytes()).err(), Some(ImportError::Damaged));
    let skills: Vec<Value> = (0..6_000).map(|one| json!({ "name": one })).collect();
    let many = json!({ "skills": skills }).to_string();
    assert_eq!(bring(many.as_bytes()).err(), Some(ImportError::TooLong));

    // What says that it comes from this app is checked too.
    let false_own = json!({
        "work": [{ "name": "Hotel Mar", "custom": { "laborGrimoire": { "end": "never", "sent": true } } }],
        "languages": [{ "language": "Maya", "custom": { "laborGrimoire": { "code": "<b>" } } }]
    });
    let found = bring(false_own.to_string().as_bytes()).expect("a JSON Resume");
    assert_eq!(found.entries.len(), 1);
    assert_eq!(found.unplaced[0].text, "Hotel Mar, custom: never, true");
    let home = Dossier::default().received("r", "resume.json", &found);
    let home = home.expect("a valid file").expect("something new");
    assert!(home.profile.facts.is_empty());
    assert!(open(&home).contains("not placed: Maya"));

    let pasted = bring("{Cook}\nHotel Mar".as_bytes()).expect("a text");
    assert_eq!(pasted.lines.len(), 2);
}
