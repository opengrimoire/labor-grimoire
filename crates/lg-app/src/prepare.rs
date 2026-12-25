//! The work in the background: the documents of each application that the person wants, one after another.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lg_core::life::{Event, Failed};
use lg_core::profile::Id;
use lg_document::DocumentError;
use lg_document::model::Document;
use lg_store::{CopiedFile, Files, LetterFiles};
use serde::Serialize;
use tempfile::TempDir;
use tokio::time::timeout;

use crate::cv::{Maker, spawn};
use crate::cv_file::UNFINISHED;
use crate::folder::create_private;
use crate::{App, AppError, CvFile, FileKind, JobRow};

/// Name of the folder of the documents in the folder of the app.
const DOCUMENTS: &str = "documents";

/// How long the work waits before it tries again something that the disk refused.
const PAUSE: Duration = Duration::from_secs(10);

/// How often the app makes the same documents while the person changes what they need. After that it keeps the last ones,
/// which say what they were made from.
const MOST_TRIES: usize = 3;

/// Where the files of the applications are. Each job has a folder.
#[derive(Debug)]
pub(crate) enum Documents {
    Kept(PathBuf),
    /// It goes away with the app.
    Temporary(TempDir),
}

impl Documents {
    pub(crate) fn kept(folder: &Path) -> Self {
        Self::Kept(folder.join(DOCUMENTS))
    }

    pub(crate) fn temporary() -> Result<Self, AppError> {
        tempfile::tempdir()
            .map(Self::Temporary)
            .map_err(|error| AppError::Folder(std::env::temp_dir(), error))
    }

    fn folder(&self) -> &Path {
        match self {
            Self::Kept(folder) => folder,
            Self::Temporary(folder) => folder.path(),
        }
    }

    /// The folder of a job. It is there only after the first file.
    pub(crate) fn of(&self, job: &str) -> PathBuf {
        self.folder().join(job)
    }

    /// The files of a job that are still there. The person can have deleted one.
    pub(crate) async fn read(&self, job: &str, files: Files) -> Result<Vec<CopiedFile>, AppError> {
        let folder = self.of(job);
        spawn(move || {
            let mut found = Vec::new();
            for name in files.all_names() {
                match std::fs::read(folder.join(name)) {
                    Ok(bytes) => found.push(CopiedFile {
                        name: name.clone(),
                        bytes,
                    }),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(AppError::Folder(folder, error)),
                }
            }
            Ok(found)
        })
        .await
    }

    /// Deletes the folders of jobs that do not exist any more, and what an end in the middle of the work left.
    fn forget(&self, jobs: &BTreeSet<Id>) -> io::Result<()> {
        let folders = match std::fs::read_dir(self.folder()) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            folders => folders?,
        };
        for folder in folders {
            let folder = folder?;
            if !folder.file_type()?.is_dir() {
                continue;
            }
            if !folder
                .file_name()
                .to_str()
                .is_some_and(|name| jobs.contains(name))
            {
                std::fs::remove_dir_all(folder.path())?;
                continue;
            }
            for file in std::fs::read_dir(folder.path())? {
                let file = file?;
                if file.file_name().to_string_lossy().starts_with(UNFINISHED) {
                    std::fs::remove_file(file.path())?;
                }
            }
        }
        Ok(())
    }
}

/// Applications that the app finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// How many there were since the app started. The next question names it.
    pub number: usize,
    /// The jobs that are new since the last question.
    pub jobs: Vec<JobRow>,
}

fn failed_to_write(error: &io::Error) -> Failed {
    if error.kind() == io::ErrorKind::StorageFull {
        Failed::Full
    } else {
        Failed::File
    }
}

fn failed_document(error: &DocumentError) -> Failed {
    match error {
        DocumentError::Signs(_) => Failed::Signs,
        DocumentError::Layout(_) | DocumentError::Write(_) => Failed::Document,
    }
}

/// Makes every kind of file of a document. Each one has to say what the document says.
fn files_of(document: &Document) -> Result<Vec<CvFile>, Failed> {
    let files = FileKind::ALL
        .into_iter()
        .map(|kind| CvFile::of(document, kind))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| failed_document(&error))?;
    if files.iter().any(|file| file.difference.is_some()) {
        return Err(Failed::Document);
    }
    Ok(files)
}

/// Writes the files of a job. All of them are ready before one goes to the disk.
fn write(maker: &Maker, folder: &Path, last: Option<&Files>) -> Result<Files, Failed> {
    let revision =
        |document: &Document| document.revision().map_err(|error| failed_document(&error));
    let cv = maker.cv().map_err(|error| failed_document(&error))?;
    let cv_files = files_of(&cv.document)?;
    let letter_files = maker.letter.as_ref().map(files_of).transpose()?;
    let names = |files: &[CvFile]| files.iter().map(|file| file.name.clone()).collect();
    let files = Files {
        source: revision(&cv.document)?,
        names: names(&cv_files),
        letter: match (&maker.letter, &letter_files) {
            (Some(letter), Some(files)) => Some(LetterFiles {
                source: revision(letter)?,
                names: names(files),
            }),
            _ => None,
        },
    };
    create_private(folder).map_err(|error| failed_to_write(&error))?;
    for file in cv_files.iter().chain(letter_files.iter().flatten()) {
        file.write(&folder.join(&file.name))
            .map_err(|error| failed_to_write(&error))?;
    }
    // After a change of the name of the person, or without the letter, old files would stay beside the new ones.
    let now: BTreeSet<&String> = files.all_names().collect();
    for old in last.iter().flat_map(|files| files.all_names()) {
        if !now.contains(old) {
            match std::fs::remove_file(folder.join(old)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(failed_to_write(&error));
                }
                _ => {}
            }
        }
    }
    Ok(files)
}

impl App {
    /// Makes the documents of the applications that wait for them, and goes on until the app ends. One application that
    /// fails does not stop the others. `report` gets what the disk or the database refused, and the work tries it again.
    pub async fn work(&self, report: impl Fn(&AppError)) {
        if let Err(error) = self.forget_unused().await {
            report(&error);
        }
        loop {
            if self.prepare_waiting(&report).await {
                self.wake.notified().await;
            } else {
                // New work and the end of the pause are the same: both are a reason to try.
                let _ = timeout(PAUSE, self.wake.notified()).await;
            }
        }
    }

    /// Deletes copies and folders without a job. An undo can need them, so it happens only before the first step.
    async fn forget_unused(&self) -> Result<(), AppError> {
        let session = self.session.lock().await;
        let steps = session.steps();
        if steps.can_undo || steps.can_redo {
            return Ok(());
        }
        self.store.forget_copies().await?;
        let jobs = self.store.jobs().await?;
        let jobs = jobs.into_iter().map(|listed| listed.id).collect();
        self.documents
            .forget(&jobs)
            .map_err(|error| AppError::Folder(self.documents.folder().to_owned(), error))
    }

    /// Gives whether nothing waits any more.
    async fn prepare_waiting(&self, report: &impl Fn(&AppError)) -> bool {
        let waiting = match self.store.jobs_to_prepare().await {
            Ok(waiting) => waiting,
            Err(error) => {
                report(&error.into());
                return false;
            }
        };
        let mut is_done = true;
        for id in waiting {
            match self.prepare(&id, report).await {
                // The person deleted it meanwhile.
                Ok(()) | Err(AppError::NoJob(_)) => {}
                Err(error) => {
                    report(&error);
                    is_done = false;
                }
            }
        }
        is_done
    }

    /// Makes the documents of one application. When something that they need changes meanwhile, it makes them again.
    async fn prepare(&self, id: &str, report: &impl Fn(&AppError)) -> Result<(), AppError> {
        let mut maker = Arc::new(self.cv_maker(id).await?);
        for number in 1..=MOST_TRIES {
            let folder = self.documents.of(id);
            let last = maker.saved.files.clone();
            let work = Arc::clone(&maker);
            let written = spawn(move || Ok::<_, AppError>(write(&work, &folder, last.as_ref())))
                .await
                .unwrap_or_else(|error| {
                    // The program has an error in this document, and it would have it again.
                    report(&error);
                    Err(Failed::Document)
                });
            // Nothing can change until the end is stored.
            let session = self.session.lock().await;
            let now = Arc::new(self.maker_now(&session, id).await?);
            if now == maker || number == MOST_TRIES {
                let (files, failed) = match written {
                    Ok(files) => (Some(files), None),
                    Err(failed) => (None, Some(failed)),
                };
                // The person can have stopped it meanwhile.
                if let Ok(life) = now.saved.life.next(Event::Finish(failed))
                    && self.store.finish(id, &life, files.as_ref()).await?
                {
                    self.finished.send_modify(|ids| ids.push(id.to_owned()));
                }
                break;
            }
            maker = now;
        }
        Ok(())
    }

    /// Waits until more applications are finished than the caller knows, and gives the new ones. The first question
    /// says 0.
    ///
    /// # Errors
    ///
    /// Fails if the jobs cannot be read.
    pub async fn progress(&self, since: usize) -> Result<Progress, AppError> {
        let mut finished = self.finished.subscribe();
        let (number, ids) = match finished.wait_for(|ids| ids.len() > since).await {
            Ok(ids) => (ids.len(), ids[since..].iter().cloned().collect()),
            // The app has the other end, so this does not happen.
            Err(_) => (since, BTreeSet::new()),
        };
        let mut jobs = Vec::new();
        let session = self.session.lock().await;
        let answering = self.answering(&session);
        for id in ids {
            if let Some(saved) = self.store.job(&id).await? {
                jobs.push(self.row_of(&answering, &saved));
            }
        }
        Ok(Progress { number, jobs })
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::{env, fs};

    use lg_core::change::Change;
    use lg_core::dossier::{Detail, Dossier};
    use lg_core::life::{Shown, Stage};
    use tokio::task::JoinHandle;

    use super::*;
    use crate::Happened;

    const PERSON: &str = include_str!("../../../fixtures/people/hector-salinas.json");
    /// Tells a copy of the test program in which folder it has to end in the middle of its work.
    const CRASHES: &str = "LG_TEST_CRASHES";
    const JOBS: usize = 5;
    const DONE: Stage = Stage::Prepared { failed: None };

    fn person() -> Vec<Change> {
        vec![Change::WriteDetail {
            detail: Detail::Name,
            text: "Lucía Ferrer".to_owned(),
        }]
    }

    async fn sample() -> App {
        let dossier = Dossier {
            profile: serde_json::from_str(PERSON).expect("a person"),
            ..Dossier::default()
        };
        App::sample(&dossier, None).await.expect("an app")
    }

    /// Saves some jobs and asks for their documents.
    async fn start(app: &App, count: usize) -> Vec<Id> {
        let mut ids = Vec::new();
        for number in 1..=count {
            let posting =
                format!("Puesto {number}\n\nRequisitos:\n- Soldadura\n- Trabajo en equipo\n");
            ids.push(app.add_job(&posting).await.expect("a job").view.row.id);
        }
        app.happen(&ids, Happened::Prepare).await.expect("a start");
        ids
    }

    fn work(app: &App) -> JoinHandle<()> {
        let app = app.clone();
        tokio::spawn(async move {
            app.work(|error| panic!("{error}")).await;
        })
    }

    /// Lets the app work until it finished this many applications.
    async fn finish(app: &App, count: usize) {
        let work = work(app);
        app.progress(count - 1).await.expect("the end");
        work.abort();
        // The app stays open as long as this task has it.
        assert!(work.await.is_err());
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .expect("the folder")
            .map(|file| {
                file.expect("a file")
                    .file_name()
                    .into_string()
                    .expect("a name")
            })
            .collect();
        names.sort();
        names
    }

    /// What the worker did. The questions of a form can still wait for the person.
    async fn stages(app: &App) -> Vec<Stage> {
        let mut stages = Vec::new();
        for row in app.jobs().await.expect("the jobs").jobs {
            stages.push(app.saved_job(&row.id).await.expect("a job").life.stage);
        }
        stages
    }

    async fn states(app: &App) -> Vec<Shown> {
        let jobs = app.jobs().await.expect("the jobs").jobs;
        jobs.into_iter().map(|job| job.state).collect()
    }

    #[tokio::test]
    async fn each_application_gets_its_own_files() {
        let app = sample().await;
        let ids = start(&app, 3).await;
        assert_eq!(states(&app).await, [Shown::Preparing; 3]);
        finish(&app, 3).await;
        assert_eq!(stages(&app).await, vec![DONE; 3]);
        for id in &ids {
            let saved = app.saved_job(id).await.expect("a job");
            let files = saved.files.expect("the files");
            let document = app.cv(id).await.expect("a CV").document;
            assert_eq!(files.source, document.revision().expect("a name"));
            assert_eq!(names(&app.documents.of(id)), {
                let mut names = files.names;
                names.sort();
                names
            });
        }
        let progress = app.progress(0).await.expect("the progress");
        assert_eq!((progress.number, progress.jobs.len()), (3, 3));
        let progress = app.progress(2).await.expect("the progress");
        assert_eq!(progress.jobs[0].id, ids[2]);
    }

    #[tokio::test]
    async fn one_application_that_fails_does_not_stop_the_others() {
        let app = sample().await;
        let ids = start(&app, 3).await;
        // Something that is not a folder has the place of the second one.
        let place = app.documents.of(&ids[1]);
        fs::write(&place, "").expect("a file");
        finish(&app, 3).await;
        let rows = app.jobs().await.expect("the jobs").jobs;
        let failed: Vec<Option<Failed>> = rows.iter().map(|row| row.failed).collect();
        assert_eq!(failed, [None, Some(Failed::File), None]);
        assert_eq!(rows[1].state, Shown::NeedsYou);

        fs::remove_file(&place).expect("the way is free");
        let again = [ids[1].clone()];
        app.happen(&again, Happened::Prepare)
            .await
            .expect("a start");
        let task = work(&app);
        app.progress(3).await.expect("the end");
        task.abort();
        assert_eq!(stages(&app).await, vec![DONE; 3]);
    }

    #[tokio::test]
    async fn a_change_during_the_work_is_in_the_files() {
        let app = sample().await;
        let ids = start(&app, 1).await;
        let task = work(&app);
        // The work has taken what it needs, and waits for its document.
        tokio::task::yield_now().await;
        app.change(&person(), None).await.expect("a name");
        app.progress(0).await.expect("the end");
        let files = app.saved_job(&ids[0]).await.expect("a job").files;
        let files = files.expect("the files");
        let now = app.cv(&ids[0]).await.expect("a CV").document;
        assert_eq!(files.source, now.revision().expect("a name"));
        assert_eq!(files.names[0], "Lucía Ferrer CV.pdf");

        // The files with another name go away.
        app.undo().await.expect("the last name");
        app.happen(&ids, Happened::Prepare).await.expect("a start");
        app.progress(1).await.expect("the end");
        task.abort();
        assert_eq!(names(&app.documents.of(&ids[0])).len(), 2);
    }

    #[tokio::test]
    async fn an_undo_stops_the_work_and_a_redo_starts_it_again() {
        let app = sample().await;
        let ids = start(&app, 2).await;
        let moved = app.undo().await.expect("an undo");
        assert_eq!((moved.job, moved.applications.len()), (None, 2));
        assert_eq!(states(&app).await, [Shown::Saved; 2]);
        let task = work(&app);
        app.redo().await.expect("a redo");
        app.progress(1).await.expect("the end");
        task.abort();
        assert_eq!(stages(&app).await, vec![DONE; 2]);
        app.undo().await.expect("an undo");
        app.remove_job(&ids[0]).await.expect("a removal");
        app.undo().await.expect("an undo");
        app.redo().await.expect("a redo");
        app.undo().await.expect("an undo");
        app.redo().await.expect("a redo");
        assert_eq!(states(&app).await, [Shown::Saved]);
    }

    /// Ends the program at once when two applications are finished and the next one is not.
    async fn crash(folder: &Path) -> ! {
        let app = App::open(folder).await.expect("an app");
        app.change(&person(), None).await.expect("a person");
        start(&app, JOBS).await;
        let _work = work(&app);
        app.progress(1).await.expect("two of them");
        std::process::abort();
    }

    #[tokio::test]
    async fn after_a_crash_the_app_finishes_the_rest() {
        if let Some(folder) = env::var_os(CRASHES) {
            crash(Path::new(&folder)).await;
        }
        let folder = tempfile::tempdir().expect("a folder");
        let status = Command::new(env::current_exe().expect("this program"))
            .args([
                "--exact",
                "prepare::tests::after_a_crash_the_app_finishes_the_rest",
            ])
            .env(CRASHES, folder.path())
            .output()
            .expect("a copy of this program")
            .status;
        assert!(!status.success());

        let app = App::open(folder.path()).await.expect("the same data");
        let waiting = app.store.jobs_to_prepare().await.expect("the jobs");
        assert!((1..JOBS - 1).contains(&waiting.len()), "{waiting:?}");
        // What a crash can leave: half a file, and the folder of a job that went away.
        let half = app.documents.of(&waiting[0]);
        create_private(&half).expect("a folder");
        fs::write(half.join(format!("{UNFINISHED}a1")), "half").expect("half a file");
        let unknown = app.documents.of("j0");
        create_private(&unknown).expect("a folder");

        finish(&app, waiting.len()).await;
        assert_eq!(stages(&app).await, vec![DONE; JOBS]);
        assert!(!unknown.exists());
        for job in app.jobs().await.expect("the jobs").jobs {
            assert_eq!(
                names(&app.documents.of(&job.id)),
                ["Lucía Ferrer CV.docx", "Lucía Ferrer CV.pdf"]
            );
        }
        let saved = app.saved_job(&waiting[0]).await.expect("a job");
        assert_eq!(saved.life.stage, Stage::Prepared { failed: None });
    }
}
