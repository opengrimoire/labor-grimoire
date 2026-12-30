//! The system can end the app at any moment. The next start goes on with the applications that were not ready.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use common::{confirm_everything, people, reader};
use lg_app::{App, Happened, Id, Language};
use lg_core::life::Shown;
use lg_document::compose::{Content, compose};
use lg_document::docx;

/// Tells the second program which home it uses.
const HOME: &str = "LG_KILLED_HOME";
const JOBS: usize = 20;
/// The moments when the app ends: how many applications have files, and how long after the last file of them.
const ENDS: [(usize, Duration); 5] = [
    (1, Duration::ZERO),
    (4, Duration::from_millis(15)),
    (8, Duration::from_millis(40)),
    (12, Duration::from_millis(5)),
    (16, Duration::from_millis(90)),
];
/// Longer than this is a failure.
const LONGEST: Duration = Duration::from_secs(120);
/// How often the test looks at the folder.
const LOOK: Duration = Duration::from_millis(2);

/// The files of each application, with the moment when each one was made.
type Made = BTreeMap<OsString, BTreeMap<OsString, SystemTime>>;

fn made(home: &Path) -> Made {
    let Ok(folders) = fs::read_dir(home.join("documents")) else {
        return Made::new();
    };
    let files = |folder: &Path| {
        let files = fs::read_dir(folder).expect("a folder");
        let files = files.map(|file| file.expect("a file"));
        // A file that is not finished can go away between the two calls.
        files
            .filter_map(|file| Some((file.file_name(), file.metadata().ok()?.modified().ok()?)))
            .collect()
    };
    folders
        .map(|folder| folder.expect("a folder"))
        .map(|folder| (folder.file_name(), files(&folder.path())))
        .collect()
}

/// The second program: the app with its work, until something ends it.
#[tokio::test]
#[ignore = "the other test starts it and kills it"]
async fn works_until_it_is_killed() {
    let home = std::env::var_os(HOME).expect("a home");
    let app = App::open(Path::new(&home)).await.expect("the app");
    app.work(|error| panic!("{error}")).await;
}

fn start(home: &Path) -> Child {
    Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", "works_until_it_is_killed", "--ignored"])
        .env(HOME, home)
        .stdout(Stdio::null())
        .spawn()
        .expect("a second program")
}

/// The jobs whose files the app knows. The files of the others can be there, but the app makes them again.
async fn finished(app: &App) -> BTreeSet<Id> {
    let jobs = app.jobs().await.expect("the jobs").jobs;
    let finished = jobs.into_iter().filter(|job| job.state != Shown::Preparing);
    finished.map(|job| job.id).collect()
}

#[tokio::test]
async fn an_app_that_is_killed_loses_nothing_and_makes_nothing_twice() {
    let folder = tempfile::tempdir().expect("a folder");
    let home = folder.path();
    let app = App::open(home)
        .await
        .expect("the app")
        .reading_with(reader());
    let person = people()
        .into_iter()
        .find(|person| person.id == "ben-carter")
        .expect("the person")
        .confirmed();
    let cv = compose(&person, &Content::all(&person), Language::En);
    let cv = docx::write(&cv).expect("a CV");
    app.receive("cv.docx", &cv).await.expect("the profile");
    confirm_everything(&app).await;
    let mut ids = Vec::new();
    for number in 1..=JOBS {
        let posting = format!("Developer {number}\n\nRequirements:\n- Python\n- SQL\n- Teamwork\n");
        ids.push(app.add_job(&posting).await.expect("a job").view.row.id);
    }
    app.happen(&ids, Happened::Prepare).await.expect("a start");
    drop(app);

    let mut before = (BTreeSet::new(), Made::new());
    for (count, pause) in ENDS {
        let mut program = start(home);
        let begin = Instant::now();
        while made(home).values().filter(|files| files.len() >= 2).count() < count {
            assert!(begin.elapsed() < LONGEST, "it does not go on");
            assert!(program.try_wait().expect("its state").is_none(), "it ended");
            tokio::time::sleep(LOOK).await;
        }
        tokio::time::sleep(pause).await;
        program.kill().expect("an end");
        program.wait().expect("an end");

        let app = App::open(home).await.expect("the app after its end");
        let now = (finished(&app).await, made(home));
        assert!(now.0.is_superset(&before.0), "an application is lost");
        assert!(now.0.len() < JOBS, "it was killed after the work");
        for id in &before.0 {
            let id = OsString::from(id.to_string());
            assert_eq!(now.1.get(&id), before.1.get(&id), "files were made twice");
        }
        before = now;
    }

    let app = App::open(home).await.expect("the app");
    let worker = app.clone();
    let work = tokio::spawn(async move { worker.work(|error| panic!("{error}")).await });
    let begin = Instant::now();
    while finished(&app).await.len() < JOBS {
        assert!(begin.elapsed() < LONGEST, "it does not end");
        tokio::time::sleep(LOOK).await;
    }
    work.abort();

    let jobs = app.jobs().await.expect("the jobs").jobs;
    let saved: BTreeSet<_> = jobs.iter().map(|job| job.id.clone()).collect();
    assert_eq!((jobs.len(), saved), (JOBS, ids.iter().cloned().collect()));
    assert!(jobs.iter().all(|job| job.failed.is_none()));
    let last = made(home);
    assert_eq!(last.len(), JOBS);
    for id in &ids {
        let name = OsString::from(id.to_string());
        if before.0.contains(id) {
            assert_eq!(
                last.get(&name),
                before.1.get(&name),
                "files were made twice"
            );
        }
        let view = app.files(id, |error| panic!("{error}")).await;
        let files = view.expect("the files").files;
        let names: BTreeSet<_> = files
            .iter()
            .map(|file| OsString::from(&file.name))
            .collect();
        let there: BTreeSet<_> = last[&name].keys().cloned().collect();
        assert_eq!(
            (files.len(), names),
            (2, there),
            "a file is left over or missing"
        );
        for file in &files {
            let path = home.join("documents").join(&name).join(&file.name);
            let bytes = fs::read(path).expect("a file");
            let sheet = lg_import::read(&bytes).expect("a file that can be read");
            assert!(!sheet.lines.is_empty());
        }
    }
}
