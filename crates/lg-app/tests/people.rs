//! The CV of every invented person, in each language and format, comes back as the same profile.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lg_app::{App, Reader};
use lg_core::dossier::{Detail, Dossier, Matter};
use lg_core::language::{Language, Words};
use lg_core::profile::{Confirmed, End, Entry, Fact, FactKind, Profile};
use lg_core::text::plain;
use lg_document::compose::{Content, compose};
use lg_document::{docx, pdf};

/// The longest wait for a CV, with the start of the process. The product promises it for 3 pages.
const LONGEST: Duration = Duration::from_secs(3);

fn people() -> Vec<Profile> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/people");
    let mut paths: Vec<_> = std::fs::read_dir(folder)
        .expect("the invented people")
        .map(|file| file.expect("a file").path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = std::fs::read(path).expect("a profile");
            serde_json::from_slice(&text).expect("a valid profile")
        })
        .collect()
}

/// The three files of a person.
fn files(profile: &Confirmed, language: Language) -> [(&'static str, Vec<u8>); 3] {
    let document = compose(profile, &Content::all(profile), language);
    [
        ("cv.pdf", pdf::write(&document).expect("a PDF").bytes),
        ("cv.docx", docx::write(&document).expect("a DOCX")),
        ("cv.txt", document.plain_text().into_bytes()),
    ]
}

fn words(words: &Words, language: Language) -> String {
    words
        .best(language)
        .map(|(_, text)| plain(text))
        .unwrap_or_default()
}

/// A fact with its kind and all fields of the kind.
fn fact(fact: &Fact, language: Language) -> String {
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

fn entry(entry: &Entry, language: Language) -> String {
    // A file shows a period that begins and ends in the same year or month as one date, and nothing tells them apart.
    let end = match (entry.start, entry.end) {
        (Some(start), End::On(end)) if start == end => End::Unknown,
        (_, end) => end,
    };
    let facts: Vec<String> = entry
        .facts
        .iter()
        .map(|item| fact(item, language))
        .collect();
    format!(
        "{:?}: {} | {} | {} | {:?} | {end:?} | {}",
        entry.kind,
        plain(&entry.organization),
        words(&entry.role, language),
        plain(&entry.place),
        entry.start,
        facts.join(" / ")
    )
}

/// Each thing of the profile in one line. A document has one introduction, the first one.
fn things(profile: &Profile, language: Language) -> BTreeSet<String> {
    let introductions = profile
        .introductions
        .iter()
        .take(1)
        .map(|text| format!("introduction: {}", words(&text.words, language)));
    let entries = profile.entries.iter().map(|item| entry(item, language));
    let facts = profile.facts.iter().map(|item| fact(item, language));
    introductions.chain(entries).chain(facts).collect()
}

/// The details of the person in one line each. A file writes no country and can leave out the start of a link.
fn details(profile: &Profile) -> BTreeSet<String> {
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

fn detail(kind: Detail, text: &str) -> String {
    let text = text.trim_start_matches("https://").trim_end_matches('/');
    format!("{kind:?}: {text}")
}

/// What waits for the person: the details, and the lines that have no place.
fn open(dossier: &Dossier) -> BTreeSet<String> {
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

#[tokio::test]
async fn every_person_comes_back_from_every_format() {
    let mut problems = Vec::new();
    let mut count = 0;
    for person in people() {
        let confirmed = person.confirmed();
        for language in &person.languages {
            let mut wanted = things(&confirmed, *language);
            wanted.extend(details(&confirmed));
            for (name, bytes) in files(&confirmed, *language) {
                let app = App::temporary(None)
                    .await
                    .expect("an app")
                    .reading_with(Reader::new(PathBuf::from(env!("CARGO_BIN_EXE_lg-reader"))));
                let begun = Instant::now();
                let received = app.receive(name, &bytes).await.expect("a CV");
                assert!(begun.elapsed() < LONGEST, "{} {name}", person.id);
                let dossier = received.view.dossier;
                let mut found = things(&dossier.profile, *language);
                found.extend(open(&dossier));
                let file = format!("{} {language:?} {name}", person.id);
                for thing in wanted.difference(&found) {
                    problems.push(format!("{file} lost {thing}"));
                }
                for thing in found.difference(&wanted) {
                    problems.push(format!("{file} found {thing}"));
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 36);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
