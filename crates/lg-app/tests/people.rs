//! The CV of every invented person, in each language and format, comes back as the same profile.

mod common;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use common::{confirm_everything, details, empty_home, entry, fact, open, people, reader, words};
use lg_app::App;
use lg_core::change::Change;
use lg_core::dossier::{Difference, Dossier, Matter, OpenMatter};
use lg_core::language::{Language, Words};
use lg_core::notes::{Note, Says};
use lg_core::profile::{Confirmed, End, Entry, Id, Profile};
use lg_core::text::is_same;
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

#[tokio::test]
async fn a_confirmed_cv_is_the_same_after_a_restart() {
    for person in people() {
        let confirmed = person.confirmed();
        let language = person.languages[0];
        let folder = tempfile::tempdir().expect("a folder");
        let home = folder.path().join("home");
        let app = App::open(&home).await.expect("an empty home");
        let app = app.reading_with(reader());
        assert!(app.profile().await.dossier.profile.entries.is_empty());
        let [(name, bytes), ..] = files(&confirmed, language);
        app.receive(name, &bytes).await.expect("a CV");
        confirm_everything(&app).await;
        let before = app.profile().await;
        drop(app);

        let after = App::open(&home)
            .await
            .expect("the same home")
            .profile()
            .await;
        assert_eq!(after.dossier, before.dossier, "{}", person.id);
        assert_eq!(after.notes, before.notes, "{}", person.id);
        let profile = after.dossier.profile.confirmed();
        assert_eq!(
            things(&profile, language),
            things(&confirmed, language),
            "{}",
            person.id
        );
        assert_eq!(details(&profile), details(&confirmed), "{}", person.id);
    }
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

/// How many things have no text in some language, for each note that says it.
fn without_words(notes: &[Note]) -> Vec<usize> {
    notes
        .iter()
        .filter_map(|note| match &note.says {
            Says::NoWords { of, .. } => Some(of.len()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn two_files_in_two_languages_become_one_profile() {
    let mut count = 0;
    for person in people() {
        if person.languages.len() < 2 {
            continue;
        }
        let confirmed = person.confirmed();
        let files = [Language::Es, Language::En].map(|language| {
            let document = compose(&confirmed, &Content::all(&confirmed), language);
            docx::write(&document).expect("a DOCX")
        });
        let app = empty_home().await;
        app.receive("es.docx", &files[0]).await.expect("a CV");
        let dossier = app
            .receive("en.docx", &files[1])
            .await
            .expect("a CV")
            .view
            .dossier;
        assert_eq!(
            dossier.profile.entries.len(),
            confirmed.entries.len(),
            "{}",
            person.id
        );
        // The person takes the names of jobs and languages from the second file, and says which lines are the same.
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
        let same = pairs(&dossier, &confirmed)
            .into_iter()
            .map(|(id, other)| Change::Join { id, other });
        let changes: Vec<Change> = names.chain(same).collect();
        let view = app.change(&changes, None).await.expect("one profile");
        // Some sentences of these people have no English on purpose, and only they are left.
        assert_eq!(
            without_words(&view.notes),
            without_words(&confirmed.notes()),
            "{}",
            person.id
        );
        for (name, bytes) in ["es.docx", "en.docx"].iter().zip(&files) {
            let again = app.receive(name, bytes).await.expect("a CV");
            let new = again.view.dossier.reviews.last().map(|review| &review.open);
            assert_eq!(
                again.view.dossier.profile, view.dossier.profile,
                "{} {name}",
                person.id
            );
            assert!(again.review.is_none(), "{} {name} {new:?}", person.id);
        }
        count += 1;
    }
    assert_eq!(count, 4);
}
