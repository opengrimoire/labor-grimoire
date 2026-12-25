//! The CV of every invented person, in each language and format, comes back as the same profile.

mod common;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use common::{details, empty_home, entry, fact, open, people, words};
use lg_core::language::Language;
use lg_core::profile::{Confirmed, End, Entry, Profile};
use lg_document::compose::{Content, compose};
use lg_document::{docx, pdf};

/// The longest wait for a CV, with the start of the process. The product promises it for 3 pages.
const LONGEST: Duration = Duration::from_secs(3);

/// The three files of a person.
fn files(profile: &Confirmed, language: Language) -> [(&'static str, Vec<u8>); 3] {
    let document = compose(profile, &Content::all(profile), language);
    [
        ("cv.pdf", pdf::write(&document).expect("a PDF").bytes),
        ("cv.docx", docx::write(&document).expect("a DOCX")),
        ("cv.txt", document.plain_text().into_bytes()),
    ]
}

/// A file shows a period that begins and ends in the same year or month as one date, and nothing tells them apart.
fn with_one_date(entry: &Entry) -> Entry {
    let mut entry = entry.clone();
    if entry.start.is_some_and(|start| entry.end == End::On(start)) {
        entry.end = End::Unknown;
    }
    entry
}

/// Each thing of the profile in one line. A document has one introduction, the first one.
fn things(profile: &Profile, language: Language) -> BTreeSet<String> {
    let introductions = profile
        .introductions
        .iter()
        .take(1)
        .map(|text| format!("introduction: {}", words(&text.words, language)));
    let entries = profile
        .entries
        .iter()
        .map(|item| entry(&with_one_date(item), language));
    let facts = profile.facts.iter().map(|item| fact(item, language));
    introductions.chain(entries).chain(facts).collect()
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
                let app = empty_home().await;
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
