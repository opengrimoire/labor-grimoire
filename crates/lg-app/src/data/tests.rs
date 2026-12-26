use std::path::PathBuf;
use std::sync::Arc;

use lg_core::change::Change;
use lg_core::dossier::{Detail, Dossier};
use lg_host::{FoundJob, browser_folder, leave};
use lg_sources::net::model::ModelError;

use super::*;
use crate::extension::tests::{FILES, Home};
use crate::server::tests::{ADDRESS, Drawer, False, KEY, new};
use crate::{Browser, BrowserState, DATABASE, Happened, Id, ServerView, Setting};

/// An invented word that no other file has.
const CANARY: &str = "Quetzalcanario";
const KEPT: &str = "Soldadora\n\nRequisitos:\n- Soldadura\n";

/// An app in a real folder, with a server whose key is in the drawer and a browser that knows the app.
struct Desk {
    home: Home,
    drawer: Arc<Drawer>,
    app: App,
}

async fn app_in(home: &Home, drawer: &Arc<Drawer>) -> App {
    let app = App::open(&home.data()).await.expect("an app");
    app.asking_models(False::new(|_| Err(ModelError::Busy), 0))
        .storing_keys_in(Arc::clone(drawer) as _)
        .connecting_with(home.connector(FILES))
}

async fn desk() -> Desk {
    let home = Home::new(&[Browser::Chrome]);
    let drawer = Arc::new(Drawer::default());
    let app = app_in(&home, &drawer).await;
    Desk { home, drawer, app }
}

/// A person with a name, a job and its documents, a server and the extension.
async fn full_desk() -> Desk {
    let desk = desk().await;
    let app = &desk.app;
    call(app, CANARY).await;
    app.save_setting(Setting::Help(true))
        .await
        .expect("a switch");
    app.connect_server(new(ADDRESS, KEY))
        .await
        .expect("a server");
    app.connect_browsers().await.expect("a connection");
    let id = add(app, KEPT).await;
    app.happen(&[id], Happened::Prepare).await.expect("a start");
    prepare(app, 0).await;
    assert!(desk.drawer.secret().is_some());
    desk
}

async fn call(app: &App, name: &str) {
    let change = Change::WriteDetail {
        detail: Detail::Name,
        text: name.to_owned(),
    };
    app.change(&[change], None).await.expect("a name");
}

async fn add(app: &App, posting: &str) -> Id {
    app.add_job(posting).await.expect("a job").view.row.id
}

/// Lets the app work until it finished one more application than these.
async fn prepare(app: &App, done: usize) {
    let worker = app.clone();
    let work = tokio::spawn(async move { worker.work(|error| panic!("{error}")).await });
    app.progress(done).await.expect("the end");
    work.abort();
    assert!(work.await.is_err());
}

async fn name(app: &App) -> String {
    let dossier = app.profile().await.dossier;
    dossier.profile.person.name.clone()
}

async fn titles(app: &App) -> Vec<String> {
    let jobs = app.jobs().await.expect("the jobs").jobs;
    jobs.into_iter().map(|job| job.opening).collect()
}

fn problem(result: Result<impl std::fmt::Debug, AppError>) -> BackupProblem {
    match result.expect_err("a refusal") {
        AppError::Backup(problem) => problem,
        other => panic!("another refusal: {other}"),
    }
}

/// Files that Windows lets nobody read while the app is open. They never have text: the first is empty, and the second
/// has numbers of pages.
const LOCKED: [&str; 2] = ["labor.lock", "labor.sqlite-shm"];

/// All files in a folder and below it.
pub(crate) fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.is_file() {
                // The socket of the door is no file that somebody can read.
                found.push(path);
            }
        }
    }
    found
}

/// Whether a file has a text.
pub(crate) fn has(file: &Path, text: &str) -> bool {
    if LOCKED
        .iter()
        .any(|name| file.file_name().is_some_and(|file| file == *name))
    {
        return false;
    }
    let bytes = fs::read(file).expect("a file");
    bytes
        .windows(text.len())
        .any(|part| part == text.as_bytes())
}

#[tokio::test]
async fn a_backup_brings_everything_back_and_leaves_the_server_alone() {
    let desk = full_desk().await;
    let app = &desk.app;
    let other = tempfile::tempdir().expect("a folder");
    let backup = other.path().join(app.backup_name());
    app.save_backup(&backup).await.expect("a backup");
    assert_eq!(files(other.path()), std::slice::from_ref(&backup));
    assert!(!has(&backup, KEY));

    call(app, "Otra persona").await;
    add(app, "Panadera\n\nRequisitos:\n- Pan\n").await;
    let view = app.choose_backup(&backup).await.expect("a backup");
    assert_eq!((view.name.as_str(), view.jobs), (CANARY, 1));
    assert_eq!(name(app).await, "Otra persona");
    // The person can take the file away before the yes.
    fs::remove_file(&backup).expect("no file");
    app.restore().await.expect("the data");

    assert_eq!(name(app).await, CANARY);
    assert_eq!(titles(app).await, ["Soldadora"]);
    assert!(!app.profile().await.steps.can_undo);
    assert_ne!(app.server().await.expect("a server"), ServerView::None);
    assert!(desk.drawer.secret().is_some());
    assert_eq!(problem(app.restore().await), BackupProblem::NotChosen);
    let left = files(&desk.home.data());
    assert!(
        !left
            .iter()
            .any(|file| file.to_string_lossy().contains(CHOSEN))
    );

    // The app makes the documents again.
    assert!(!desk.home.data().join("documents").exists());
    prepare(app, 1).await;
    let id = &app.jobs().await.expect("the jobs").jobs[0].id;
    let made = app.files(id, |error| panic!("{error}")).await;
    let view = made.expect("the documents");
    assert!(!view.files.is_empty());
    assert!(!files(&desk.home.data().join("documents")).is_empty());
}

#[tokio::test]
async fn a_backup_works_on_another_computer() {
    let old = full_desk().await;
    let other = tempfile::tempdir().expect("a folder");
    let backup = other.path().join("copy.sqlite");
    fs::write(&backup, "an older file with this name").expect("a file");
    old.app.save_backup(&backup).await.expect("a backup");

    let new = desk().await;
    new.app.choose_backup(&backup).await.expect("a backup");
    new.app.restore().await.expect("the data");
    drop(new.app);
    let again = app_in(&new.home, &new.drawer).await;
    assert_eq!(name(&again).await, CANARY);
    assert_eq!(titles(&again).await, ["Soldadora"]);
    assert_eq!(again.server().await.expect("no server"), ServerView::None);
}

#[tokio::test]
async fn a_file_that_is_no_backup_changes_nothing() {
    let desk = full_desk().await;
    let app = &desk.app;
    let other = tempfile::tempdir().expect("a folder");
    let whole = other.path().join("whole.sqlite");
    app.save_backup(&whole).await.expect("a backup");
    let bytes = fs::read(&whole).expect("the backup");
    let write = |name: &str, bytes: &[u8]| {
        let path = other.path().join(name);
        fs::write(&path, bytes).expect("a file");
        path
    };
    let large = write("large", b"");
    File::options()
        .write(true)
        .open(&large)
        .and_then(|file| file.set_len(LARGEST + 1))
        .expect("a large file");
    for (path, expected) in [
        (write("text", b"a letter"), BackupProblem::Damaged),
        (write("empty", b""), BackupProblem::Damaged),
        (
            write("half", &bytes[..bytes.len() / 2]),
            BackupProblem::Damaged,
        ),
        (large, BackupProblem::TooLarge),
        (other.path().join("nothing"), BackupProblem::Unreadable),
        (other.path().to_owned(), BackupProblem::Unreadable),
    ] {
        // A good one that was chosen before does not stay in the place of a bad one.
        app.choose_backup(&whole).await.expect("a backup");
        assert_eq!(
            problem(app.choose_backup(&path).await),
            expected,
            "{path:?}"
        );
        assert_eq!(problem(app.restore().await), BackupProblem::NotChosen);
    }
    assert_eq!(name(app).await, CANARY);
    assert_eq!(titles(app).await, ["Soldadora"]);
}

#[tokio::test]
async fn a_backup_never_goes_into_the_folder_of_the_data() {
    let desk = desk().await;
    let data = desk.home.data();
    for path in [data.join(DATABASE), data.join("copy.sqlite")] {
        let result = desk.app.save_backup(&path).await;
        assert_eq!(problem(result), BackupProblem::Inside);
    }
    call(&desk.app, CANARY).await;
}

#[tokio::test]
async fn a_backup_that_waited_when_the_app_ended_goes_away() {
    let desk = desk().await;
    let old = desk.home.data().join(format!("{CHOSEN}abc"));
    fs::create_dir(&old).expect("a folder");
    fs::write(old.join("backup.sqlite"), CANARY).expect("a file");
    drop(desk.app);
    app_in(&desk.home, &desk.drawer).await;
    assert!(!old.exists());
}

#[tokio::test]
async fn deleting_everything_leaves_no_trace() {
    let desk = full_desk().await;
    let app = &desk.app;
    let data = desk.home.data();
    let waiting = FoundJob {
        title: CANARY.to_owned(),
        ..FoundJob::default()
    };
    leave(&data, &waiting).expect("a place");
    app.see_extension(Browser::Chrome).await.expect("a day");
    assert!(files(&data).iter().any(|file| has(file, CANARY)));

    assert_eq!(app.delete_everything().await.expect("the end"), []);
    assert_eq!(app.profile().await.dossier, Arc::new(Dossier::default()));
    assert!(!app.profile().await.steps.can_undo);
    assert_eq!(titles(app).await, [""; 0]);
    assert!(!app.preferences().await.expect("the settings").help);
    assert_eq!(desk.drawer.secret(), None);
    assert!(files(&browser_folder(&data)).is_empty());
    for file in files(&data) {
        assert!(!has(&file, CANARY), "{}", file.display());
        assert!(!has(&file, KEY), "{}", file.display());
    }

    // The browser still runs the extension, and the next start does not connect it again.
    app.see_extension(Browser::Chrome).await.expect("no day");
    app.refresh_extension().await.expect("no extension");
    let view = app.extension().await.expect("a view").expect("a computer");
    assert_eq!(view.folder, None);
    assert_eq!(view.browsers[0].state, BrowserState::Found);
    assert!(files(&browser_folder(&data)).is_empty());

    // The person can begin again.
    call(app, "Otra persona").await;
    add(app, KEPT).await;
}

#[tokio::test]
async fn what_stays_after_deleting_is_said() {
    let desk = full_desk().await;
    desk.drawer.lock(true);
    let left = desk.app.delete_everything().await.expect("the end");
    assert_eq!(left, [Left::Key]);
    assert_eq!(name(&desk.app).await, "");
}
