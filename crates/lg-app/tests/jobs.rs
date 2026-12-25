//! The CV of every invented person for each of their jobs. A failure names only the job, because the text of some of
//! them is kept unread to measure the methods.

#[path = "common/people.rs"]
mod people;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::{env, fs};

use lg_app::{App, Cv, CvFile, FileKind};
use lg_core::dossier::Dossier;
use lg_core::language::Words;
use lg_core::profile::{End, EntryKind, Profile, State};
use lg_document::pdf;
use people::people;

/// The year in which the postings were written.
const YEAR: i16 = 2026;

/// A job with its CV, and the files of it.
struct Made {
    name: String,
    cv: Cv,
    files: Vec<CvFile>,
}

/// The jobs of each of these people.
async fn cvs(people: Vec<Profile>) -> BTreeMap<String, Vec<Made>> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut paths: Vec<PathBuf> = ["jobs", "held/jobs"]
        .iter()
        .flat_map(|folder| fs::read_dir(fixtures.join(folder)).expect("the jobs"))
        .map(|file| file.expect("a file").path())
        .collect();
    paths.sort();
    let mut all: BTreeMap<String, Vec<Made>> = BTreeMap::new();
    for person in people {
        let id = person.id.clone();
        let dossier = Dossier {
            profile: person,
            ..Dossier::default()
        };
        let app = App::sample(&dossier, None)
            .await
            .expect("an app")
            .at(format!("{YEAR}-03-10T09:00:00-06:00[America/Mexico_City]")
                .parse()
                .expect("a time"));
        for path in &paths {
            let name = path.file_stem().expect("a name").to_string_lossy();
            if !name.starts_with(&id) {
                continue;
            }
            let text = fs::read_to_string(path).expect("a posting");
            let job = app.add_job(&text).await.expect("a job").view.row.id;
            let cv = app.cv(&job).await.expect("a CV");
            let mut files = Vec::new();
            for kind in FileKind::ALL {
                files.push(app.cv_file(&job, kind).await.expect("a file"));
            }
            all.entry(id.clone()).or_default().push(Made {
                name: name.into_owned(),
                cv,
                files,
            });
        }
    }
    all
}

#[tokio::test]
async fn every_job_gets_its_own_cv_that_a_machine_reads_whole() {
    let all = cvs(people()).await;
    assert_eq!(all.values().map(Vec::len).sum::<usize>(), 24);
    for person in people() {
        let confirmed = person.confirmed();
        let cvs = &all[&person.id];
        for Made { name, cv, files } in cvs {
            assert_eq!((cv.pages, cv.is_longer), (1, false), "{name}");
            let page = pdf::write(&cv.document).expect("a PDF");
            assert_eq!(page.pages, cv.pages, "{name}");
            for (file, kind) in files.iter().zip(FileKind::ALL) {
                assert!(file.difference.is_none(), "{name}");
                let expected = format!("{} CV.{}", confirmed.person.name, kind.extension());
                assert_eq!(file.name, expected);
            }
            assert_eq!(files[0].bytes, page.bytes, "{name}");

            let shown: BTreeSet<&str> =
                cv.choices.iter().map(|choice| choice.id.as_str()).collect();
            let recent = confirmed.entries.iter().filter(|entry| {
                let is_old = matches!(entry.end, End::On(date) if YEAR - date.year() > 10);
                entry.kind == EntryKind::Job && !is_old
            });
            for entry in recent {
                assert!(shown.contains(entry.id.as_str()), "{name} has a gap");
            }
        }
        let texts: BTreeSet<String> = cvs
            .iter()
            .map(|made| made.cv.document.plain_text())
            .collect();
        assert_eq!(texts.len(), cvs.len(), "{} has two equal CVs", person.id);
    }
}

/// The wordings of everything that the person confirmed, by its name. It reads the profile as it is stored, without the
/// step of the app that leaves the drafts out.
fn confirmed_words(profile: &Profile) -> BTreeMap<String, Vec<String>> {
    fn wordings(words: &Words) -> impl Iterator<Item = String> {
        [&words.es, &words.en]
            .into_iter()
            .flatten()
            .filter(|text| !text.trim().is_empty())
            .map(|text| one_space(text))
    }
    let mut all = BTreeMap::new();
    for one in &profile.introductions {
        if one.state == State::Confirmed {
            all.insert(one.id.to_string(), wordings(&one.words).collect());
        }
    }
    for entry in &profile.entries {
        if entry.state == State::Confirmed {
            let place = [&entry.organization, &entry.place].map(|text| one_space(text));
            let mut texts: Vec<String> = wordings(&entry.role).collect();
            texts.extend([place.join(", "), place[0].clone(), place[1].clone()]);
            all.insert(entry.id.to_string(), texts);
        }
    }
    for (entry, fact) in profile.all_facts() {
        let is_confirmed = entry.is_none_or(|entry| entry.state == State::Confirmed);
        if is_confirmed && fact.state == State::Confirmed {
            all.insert(fact.id.to_string(), wordings(&fact.words).collect());
        }
    }
    all
}

fn one_space(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[tokio::test]
async fn every_line_is_something_that_the_person_confirmed() {
    // One of three things waits for the person, as after an import.
    let mut waiting = people();
    for profile in &mut waiting {
        let facts = profile
            .entries
            .iter_mut()
            .flat_map(|entry| &mut entry.facts);
        for fact in facts.chain(&mut profile.facts).step_by(3) {
            fact.state = State::Draft;
        }
        if let Some(entry) = profile.entries.last_mut() {
            entry.state = State::Draft;
        }
        if let Some(introduction) = profile.introductions.first_mut() {
            introduction.state = State::Draft;
        }
    }
    for profiles in [people(), waiting] {
        let all = cvs(profiles.clone()).await;
        let mut lines = 0;
        for profile in &profiles {
            let confirmed = confirmed_words(profile);
            for Made { name, cv, .. } in &all[&profile.id] {
                cv.document.each_text(|source, text| {
                    let (Some(source), false) = (source, text.is_empty()) else {
                        return;
                    };
                    lines += 1;
                    let words = confirmed.get(source.as_str());
                    let words = words.unwrap_or_else(|| panic!("{name} uses {source}"));
                    let is_said = words.iter().any(|words| {
                        // A language has its level behind it, and a certificate its organization and date.
                        let rest = text.strip_prefix(words.as_str());
                        rest.is_some_and(|rest| {
                            rest.is_empty() || rest.starts_with(" (") || rest.starts_with(", ")
                        })
                    });
                    assert!(is_said, "{name} changes the words of {source}");
                });
            }
        }
        assert!(lines > 400, "only {lines} lines");
    }
}
