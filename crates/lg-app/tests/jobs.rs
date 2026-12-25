//! The CV of every invented person for each of their jobs. A failure names only the job, because the text of some of
//! them is kept unread to measure the methods.

#[path = "common/people.rs"]
mod people;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::{env, fs};

use lg_app::{App, Cv, CvFile, FileKind};
use lg_core::dossier::Dossier;
use lg_core::profile::{End, EntryKind};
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

/// The jobs of each person.
async fn cvs() -> BTreeMap<String, Vec<Made>> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut paths: Vec<PathBuf> = ["jobs", "held/jobs"]
        .iter()
        .flat_map(|folder| fs::read_dir(fixtures.join(folder)).expect("the jobs"))
        .map(|file| file.expect("a file").path())
        .collect();
    paths.sort();
    let mut all: BTreeMap<String, Vec<Made>> = BTreeMap::new();
    for person in people() {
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
    let all = cvs().await;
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
