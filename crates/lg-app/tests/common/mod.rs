//! What a profile says in lines that a test can compare.
#![allow(dead_code, reason = "each test uses a part of the shared code")]

mod people;

use std::collections::BTreeSet;
use std::path::PathBuf;

use lg_app::{App, Reader};
use lg_core::change::Change;
use lg_core::dossier::{Detail, Difference, Dossier, Matter, OpenMatter};
use lg_core::language::{Language, Words};
use lg_core::profile::{Entry, Fact, FactKind, Id, Profile};
use lg_core::text::{is_same, plain};
pub use people::people;

/// The program that reads files.
pub fn reader() -> Reader {
    Reader::new(PathBuf::from(env!("CARGO_BIN_EXE_lg-reader")))
}

/// An empty home that keeps nothing.
pub async fn empty_home() -> App {
    App::temporary(None)
        .await
        .expect("an app")
        .reading_with(reader())
}

/// Says yes to everything that waits.
pub async fn confirm_everything(app: &App) {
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
    app.change(&changes, None).await.expect("a yes");
}

pub fn words(words: &Words, language: Language) -> String {
    words
        .best(language)
        .map(|(_, text)| plain(text))
        .unwrap_or_default()
}

/// A fact with its kind and all fields of the kind.
pub fn fact(fact: &Fact, language: Language) -> String {
    let words = words(&fact.words, language);
    match &fact.kind {
        FactKind::Statement => format!("statement: {words}"),
        FactKind::Skill => format!("skill: {words}"),
        FactKind::License => format!("license: {words}"),
        FactKind::Language { language, level } => {
            format!("language: {words}, {language} {level:?}")
        }
        FactKind::Certificate { organization, date } => {
            format!("certificate: {words}, {}, {date:?}", plain(organization))
        }
    }
}

pub fn entry(entry: &Entry, language: Language) -> String {
    let facts: Vec<String> = entry
        .facts
        .iter()
        .map(|item| fact(item, language))
        .collect();
    format!(
        "{:?}: {} | {} | {} | {:?} | {:?} | {}",
        entry.kind,
        plain(&entry.organization),
        words(&entry.role, language),
        plain(&entry.place),
        entry.start,
        entry.end,
        facts.join(" / ")
    )
}

pub fn detail(kind: Detail, text: &str) -> String {
    let text = text.trim_start_matches("https://").trim_end_matches('/');
    format!("{kind:?}: {text}")
}

/// The details of the person in one line each, except the country.
pub fn details(profile: &Profile) -> BTreeSet<String> {
    let person = &profile.person;
    let links = person
        .links
        .iter()
        .map(|link| detail(Detail::Link, &link.url));
    [
        (Detail::Name, &person.name),
        (Detail::Email, &person.email),
        (Detail::Phone, &person.phone),
        (Detail::Place, &person.place),
    ]
    .into_iter()
    .filter(|(_, text)| !text.is_empty())
    .map(|(kind, text)| detail(kind, text))
    .chain(links)
    .collect()
}

/// What waits for the person: the details, and the lines that have no place.
pub fn open(dossier: &Dossier) -> BTreeSet<String> {
    dossier
        .reviews
        .iter()
        .flat_map(|review| &review.open)
        .map(|open| match &open.matter {
            Matter::Detail { detail: kind, text } => detail(*kind, text),
            Matter::Unplaced { text } => format!("not placed: {text}"),
            Matter::Differs { of, difference } => format!("differs: {of} {difference:?}"),
        })
        .collect()
}

/// The two facts, introductions or entries that say the same in the profile that the files were made from.
fn pairs(dossier: &Dossier, truth: &Profile) -> Vec<(Id, Id)> {
    let known: Vec<&Words> = truth
        .all_facts()
        .map(|(_, fact)| &fact.words)
        .chain(truth.introductions.iter().map(|text| &text.words))
        .collect();
    let profile = &dossier.profile;
    let found: Vec<(&Id, &Words)> = profile
        .all_facts()
        .map(|(_, fact)| (&fact.id, &fact.words))
        .chain(
            profile
                .introductions
                .iter()
                .map(|text| (&text.id, &text.words)),
        )
        .collect();
    let only = |wanted: &Words, language: Language| {
        let wanted = wanted.get(language)?;
        let is_it = |words: &Words| {
            words.iter().count() == 1
                && words
                    .get(language)
                    .is_some_and(|text| is_same(text, wanted))
        };
        found
            .iter()
            .find(|(_, words)| is_it(words))
            .map(|(id, _)| *id)
    };
    known
        .into_iter()
        .filter_map(|words| {
            let one = only(words, Language::Es)?;
            let other = only(words, Language::En)?;
            Some((one.clone(), other.clone()))
        })
        .collect()
}

/// Takes the names of jobs and languages from the second file, and says which lines are the same.
pub fn one_profile(dossier: &Dossier, truth: &Profile) -> Vec<Change> {
    let names = dossier.reviews.iter().flat_map(|review| {
        let is_wording = |open: &&OpenMatter| {
            matches!(
                open.matter,
                Matter::Differs {
                    difference: Difference::Role { .. } | Difference::Words { .. },
                    ..
                }
            )
        };
        review
            .open
            .iter()
            .filter(is_wording)
            .map(|open| Change::Accept {
                review: review.id.clone(),
                matter: open.id.clone(),
            })
    });
    let same = pairs(dossier, truth)
        .into_iter()
        .map(|(id, other)| Change::Join { id, other });
    names.chain(same).collect()
}
