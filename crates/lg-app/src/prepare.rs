//! The work in the background: the documents of each application that the person wants, one after another.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lg_core::life::{Event, Failed};
use lg_core::profile::Id;
use lg_document::DocumentError;
use lg_document::model::{Document, Kind};
use lg_store::{CopiedFile, Files, LetterFiles, Write};
use serde::Serialize;
use tempfile::TempDir;
use tokio::time::timeout;

use crate::cv::{Maker, spawn};
use crate::cv_file::{UNFINISHED, unfinished};
use crate::folder::create_private;
use crate::sent::{SENT, files_of as files_of_copy, lay_out};
use crate::{App, AppError, CvFile, FileKind, JobRow, open};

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

    /// The folder of the data. There is none when nothing is kept.
    pub(crate) fn data(&self) -> Option<PathBuf> {
        match self {
            Self::Kept(folder) => folder.parent().map(Path::to_owned),
            Self::Temporary(_) => None,
        }
    }

    /// Deletes the files of all jobs. Who calls it has the turn of the folder.
    pub(crate) async fn clear(&self) -> Result<(), AppError> {
        let folder = self.folder().to_owned();
        let is_kept = matches!(self, Self::Kept(_));
        spawn(move || {
            // The next file makes the folder again, but not the one that a temporary app got from the system.
            let done = std::fs::remove_dir_all(&folder).and_then(|()| {
                if is_kept {
                    Ok(())
                } else {
                    std::fs::create_dir(&folder)
                }
            });
            match done {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    Err(AppError::Folder(folder, error))
                }
                _ => Ok(()),
            }
        })
        .await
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

/// A change without the interface.
#[derive(Debug)]
pub(crate) enum Finished {
    /// The work in the background changed a job.
    Job(Id),
    /// The extension of the browser changed something, mostly a job.
    Browser(Option<Id>),
    /// The app asked the site of a company.
    Company,
}

/// What changed without the interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// How many changes there were since the app started. The next question names it.
    pub number: usize,
    /// The jobs that changed since the last question.
    pub jobs: Vec<JobRow>,
    /// The extension of the browser changed something. A job can be new then, and there are other steps to undo.
    pub from_browser: bool,
    /// The app read the jobs of a company that the person follows, or tried it.
    pub companies: bool,
}

/// One file that the person can attach to an application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReadyFile {
    /// Its name in the folder.
    pub name: String,
    /// What it is.
    pub document: Kind,
    /// How it is written.
    pub kind: FileKind,
}

/// The files of an application now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FilesView {
    /// The row of the list, which says why there can be none.
    #[serde(flatten)]
    pub row: JobRow,
    /// The files that are in the folder, with the CV first.
    pub files: Vec<ReadyFile>,
}

/// The files with what each one is. They have the order in which they were made.
fn ready_files(files: &Files) -> impl Iterator<Item = ReadyFile> {
    let of = |document, names: &[String]| {
        FileKind::ALL
            .into_iter()
            .zip(names)
            .map(|(kind, name)| ReadyFile {
                name: name.clone(),
                document,
                kind,
            })
            .collect::<Vec<_>>()
    };
    let letter = files
        .letter
        .as_ref()
        .map_or(&[][..], |letter| &letter.names);
    of(Kind::Cv, &files.names)
        .into_iter()
        .chain(of(Kind::Letter, letter))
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

/// Makes and writes the files of a job. Without `anew`, files that say the same as the documents now stay as they are.
///
/// The files of a job always come from one moment. All the new ones are whole on the disk before the first old one goes,
/// and all the old ones are gone before the first new one gets its name. After an end in the middle, one is missing, so
/// the next try makes all of them again.
fn write(maker: &Maker, folder: &Path, last: Option<&Files>, anew: bool) -> Result<Files, Failed> {
    let cv = maker.cv().map_err(|error| failed_document(&error))?;
    let sources = Sources::of(&cv.document, maker.letter.as_ref())
        .map_err(|error| failed_document(&error))?;
    if !anew
        && let Some(last) = last
        && sources.made(last)
        && last.all_names().all(|name| folder.join(name).is_file())
    {
        return Ok(last.clone());
    }
    let cv_files = files_of(&cv.document)?;
    let letter_files = maker.letter.as_ref().map(files_of).transpose()?;
    let names = |files: &[CvFile]| files.iter().map(|file| file.name.clone()).collect();
    let files = Files {
        source: sources.cv,
        names: names(&cv_files),
        letter: match (sources.letter, &letter_files) {
            (Some(source), Some(files)) => Some(LetterFiles {
                source,
                names: names(files),
            }),
            _ => None,
        },
    };
    let all = cv_files.iter().chain(letter_files.iter().flatten());
    swap(folder, last, all).map_err(|error| failed_to_write(&error))?;
    Ok(files)
}

/// Puts the new files of a job in the place of the last ones, which can have other names.
fn swap<'a>(
    folder: &Path,
    last: Option<&Files>,
    files: impl Iterator<Item = &'a CvFile>,
) -> io::Result<()> {
    create_private(folder)?;
    let ready = files
        .map(|file| {
            let path = folder.join(&file.name);
            Ok((unfinished(&path, &file.bytes)?, path))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let old = last
        .iter()
        .flat_map(|files| files.all_names())
        .map(|name| folder.join(name));
    for path in old.chain(ready.iter().map(|(_, path)| path.clone())) {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    for (file, path) in ready {
        file.persist(path)?;
    }
    Ok(())
}

/// The revisions of the documents that files come from.
struct Sources {
    cv: String,
    letter: Option<String>,
}

impl Sources {
    fn of(cv: &Document, letter: Option<&Document>) -> Result<Self, DocumentError> {
        Ok(Self {
            cv: cv.revision()?,
            letter: letter.map(Document::revision).transpose()?,
        })
    }

    /// Whether files say the same as these documents.
    fn made(&self, files: &Files) -> bool {
        let letter = files.letter.as_ref().map(|letter| &letter.source);
        files.source == self.cv && letter == self.letter.as_ref()
    }
}

/// Whether the files of an application say the same as its documents now. Documents that cannot be made say nothing.
pub(crate) async fn is_current(maker: Maker, files: Files) -> Result<bool, AppError> {
    spawn(move || {
        let sources = maker
            .cv()
            .and_then(|cv| Sources::of(&cv.document, maker.letter.as_ref()));
        Ok::<_, AppError>(sources.is_ok_and(|sources| sources.made(&files)))
    })
    .await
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
        let _folder = self.folder.lock().await;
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

    /// Makes the documents of one application that waits for them.
    async fn prepare(&self, id: &str, report: &impl Fn(&AppError)) -> Result<(), AppError> {
        let _folder = self.folder.lock().await;
        if self.make(id, true, report).await? {
            self.tell(Finished::Job(id.to_owned()));
        }
        Ok(())
    }

    /// Makes the documents of one application, and stores which ones it has. When something that they need changes
    /// meanwhile, it makes them again. Gives whether it stored something. The caller has the lock of the folder.
    ///
    /// With `anew` it writes files that are already there and up to date too.
    pub(crate) async fn make(
        &self,
        id: &str,
        anew: bool,
        report: &impl Fn(&AppError),
    ) -> Result<bool, AppError> {
        let mut maker = Arc::new(self.cv_maker(id).await?);
        let mut number = 1;
        loop {
            let folder = self.documents.of(id);
            let last = maker.saved.files.clone();
            let work = Arc::clone(&maker);
            let written =
                spawn(move || Ok::<_, AppError>(write(&work, &folder, last.as_ref(), anew)))
                    .await
                    .unwrap_or_else(|error| {
                        // The program has an error in this document, and it would have it again.
                        report(&error);
                        Err(Failed::Document)
                    });
            // Nothing can change until the end is stored.
            let session = self.session.lock().await;
            let now = Arc::new(self.maker_now(&session, id).await?);
            if now != maker && number < MOST_TRIES {
                maker = now;
                number += 1;
                continue;
            }
            let (files, failed) = match written {
                Ok(files) => (Some(files), None),
                Err(failed) => (None, Some(failed)),
            };
            // The person can have stopped it meanwhile. The new files took the place of the last ones anyway.
            let Ok(life) = now.saved.life.next(Event::Finish(failed)) else {
                if let Some(files) = &files
                    && now.saved.files.as_ref() != Some(files)
                {
                    self.store
                        .write(&[Write::Files(&now.saved.id, files)])
                        .await?;
                }
                return Ok(false);
            };
            if life == now.saved.life && (files.is_none() || files == now.saved.files) {
                return Ok(false);
            }
            return Ok(self.store.finish(id, &life, files.as_ref()).await?);
        }
    }

    /// The files of an application, ready to use. When the CV or the letter changed after they were made, or one is
    /// gone, a prepared application gets new ones. Nothing is made for a job that is only saved. After the sending they
    /// are the files of the copy. `report` gets an error of the app in a document.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, the copy of what was sent is gone, or the data cannot be read or stored.
    pub async fn files(&self, id: &str, report: impl Fn(&AppError)) -> Result<FilesView, AppError> {
        let _folder = self.folder.lock().await;
        self.files_now(id, &report).await
    }

    /// [`App::files`], for a caller that has the lock of the folder.
    async fn files_now(
        &self,
        id: &str,
        report: &impl Fn(&AppError),
    ) -> Result<FilesView, AppError> {
        if self.saved_job(id).await?.life.is_prepared() {
            self.make(id, false, report).await?;
        }
        let session = self.session.lock().await;
        let saved = self.saved_job(id).await?;
        let row = self.row_of(&self.answering(&session), &saved);
        if let Some(copy) = self.sent_copy(&saved.life).await? {
            let files = files_of_copy(&copy);
            return Ok(FilesView { row, files });
        }
        let folder = self.documents.of(id);
        // The last ones can say something else than the CV on the screen, and only a prepared application gets new ones.
        let is_current = match &saved.files {
            Some(files) if row.failed.is_none() => {
                saved.life.is_prepared()
                    || is_current(self.maker_now(&session, id).await?, files.clone()).await?
            }
            _ => false,
        };
        let files = match saved.files {
            Some(files) if is_current => ready_files(&files)
                .filter(|file| folder.join(&file.name).is_file())
                .collect(),
            _ => Vec::new(),
        };
        Ok(FilesView { row, files })
    }

    /// Shows the files of an application in their folder, after it made them again if that was necessary. Without files
    /// it opens nothing. What was sent has a folder of its own, with the files of the copy.
    ///
    /// # Errors
    ///
    /// Fails like [`App::files`], or if the files of the copy cannot be written or the system cannot show a folder.
    pub async fn show_files(
        &self,
        id: &str,
        report: impl Fn(&AppError),
    ) -> Result<FilesView, AppError> {
        let guard = self.folder.lock().await;
        let view = self.files_now(id, &report).await?;
        let Some(first) = view.files.first() else {
            return Ok(view);
        };
        let mut folder = self.documents.of(id);
        if let Some(copy) = self.sent_copy(&self.saved_job(id).await?.life).await? {
            folder.push(SENT);
            let place = folder.clone();
            spawn(move || lay_out(&place, &copy).map_err(AppError::Save)).await?;
        }
        drop(guard);
        let file = folder.join(&first.name);
        self.opener.open(&open::Target::File(file)).await?;
        Ok(view)
    }

    /// One file of an application as [`App::files`] gives it, with its name and its bytes.
    pub(crate) async fn file(
        &self,
        id: &str,
        document: Kind,
        kind: FileKind,
        report: impl Fn(&AppError),
    ) -> Result<Option<(String, Vec<u8>)>, AppError> {
        let _folder = self.folder.lock().await;
        let files = self.files_now(id, &report).await?.files;
        let is_asked = |file: &ReadyFile| file.document == document && file.kind == kind;
        let Some(name) = files.into_iter().find(is_asked).map(|file| file.name) else {
            return Ok(None);
        };
        let bytes = match self.sent_copy(&self.saved_job(id).await?.life).await? {
            Some(copy) => {
                let mut files = copy.files.into_iter();
                files.find(|file| file.name == name).map(|file| file.bytes)
            }
            None => {
                let path = self.documents.of(id).join(&name);
                Some(spawn(move || std::fs::read(path).map_err(AppError::Save)).await?)
            }
        };
        Ok(bytes.map(|bytes| (name, bytes)))
    }

    /// Lets the interface know that something changed without it.
    pub(crate) fn tell(&self, change: Finished) {
        self.finished.send_modify(|all| all.push(change));
    }

    /// Waits until there are more changes than the caller knows, and gives the new ones. The first question says 0.
    ///
    /// # Errors
    ///
    /// Fails if the jobs cannot be read.
    pub async fn progress(&self, since: usize) -> Result<Progress, AppError> {
        let mut finished = self.finished.subscribe();
        let mut number = since;
        let mut ids = BTreeSet::new();
        let mut from_browser = false;
        let mut companies = false;
        // The app has the other end, so there is always an answer.
        if let Ok(all) = finished.wait_for(|all| all.len() > since).await {
            number = all.len();
            for change in &all[since..] {
                match change {
                    Finished::Job(id) => ids.extend([id.clone()]),
                    Finished::Browser(id) => {
                        from_browser = true;
                        ids.extend(id.clone());
                    }
                    Finished::Company => companies = true,
                }
            }
        }
        let mut jobs = Vec::new();
        let session = self.session.lock().await;
        let answering = self.answering(&session);
        for id in ids {
            if let Some(saved) = self.store.job(&id).await? {
                jobs.push(self.row_of(&answering, &saved));
            }
        }
        Ok(Progress {
            number,
            jobs,
            from_browser,
            companies,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::{env, fs};

    use lg_core::change::Change;
    use lg_core::dossier::{Detail, Dossier};
    use lg_core::letter::{LetterChange, Place};
    use lg_core::life::{Shown, Stage};
    use tokio::task::JoinHandle;

    use super::*;
    use crate::{Happened, Opener};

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

    /// The names that the person can attach now.
    async fn ready(app: &App, id: &Id) -> Vec<String> {
        let view = app.files(id, |error| panic!("{error}")).await;
        let files = view.expect("the files").files;
        files.into_iter().map(|file| file.name).collect()
    }

    #[tokio::test]
    async fn files_are_made_again_only_when_they_are_old() {
        let app = sample().await;
        let id = &start(&app, 1).await[0];
        assert_eq!(ready(&app, id).await, [""; 0]);
        finish(&app, 1).await;
        let first = ready(&app, id).await;
        assert_eq!(
            first,
            names(&app.documents.of(id))
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
        );

        // Nobody touches a file that is up to date.
        let pdf = app.documents.of(id).join(&first[0]);
        fs::write(&pdf, "mine").expect("a file");
        ready(&app, id).await;
        assert_eq!(fs::read(&pdf).expect("a file"), b"mine");
        // One that is gone comes back, and so does everything after a change.
        fs::remove_file(&pdf).expect("a file");
        assert_eq!(ready(&app, id).await, first);
        assert!(fs::read(&pdf).expect("a file").starts_with(b"%PDF"));
        app.change(&person(), None).await.expect("a name");
        let second = ["Lucía Ferrer CV.pdf", "Lucía Ferrer CV.docx"];
        assert_eq!(ready(&app, id).await, second);
        assert_eq!(names(&app.documents.of(id)).len(), 2);
        // It is not a step, and nobody waits for it.
        assert_eq!(app.progress(0).await.expect("the progress").number, 1);
        app.undo().await.expect("the last name");
        assert_eq!(ready(&app, id).await, first);
    }

    #[tokio::test]
    async fn nothing_is_made_before_or_after_the_work_of_the_person() {
        let app = sample().await;
        let ids = start(&app, 1).await;
        app.undo().await.expect("a job that is only saved");
        assert_eq!(ready(&app, &ids[0]).await, [""; 0]);
        assert!(!app.documents.of(&ids[0]).exists());

        app.redo().await.expect("a start");
        finish(&app, 1).await;
        let sent = ready(&app, &ids[0]).await;
        let send = Happened::Send { on: None };
        app.happen(&ids, send).await.expect("it was sent");
        app.change(&person(), None).await.expect("a name");
        assert_eq!(ready(&app, &ids[0]).await, sent);
    }

    #[tokio::test]
    async fn a_failure_goes_away_with_its_cause() {
        let app = sample().await;
        let id = &start(&app, 1).await[0];
        let place = app.documents.of(id);
        fs::write(&place, "").expect("a file in the place of the folder");
        finish(&app, 1).await;
        let view = app.files(id, |error| panic!("{error}")).await;
        let view = view.expect("the reason");
        assert_eq!((view.row.failed, view.files.len()), (Some(Failed::File), 0));

        fs::remove_file(&place).expect("the way is free");
        assert_eq!(ready(&app, id).await.len(), 2);
        assert_eq!(stages(&app).await, [DONE]);
    }

    #[tokio::test]
    async fn a_letter_has_files_only_while_it_is_ready() {
        let app = sample().await;
        let id = &start(&app, 1).await[0];
        finish(&app, 1).await;
        let cv = ready(&app, id).await;
        let change = LetterChange::Write {
            place: Place::Why,
            text: "I live close by.".to_owned(),
        };
        app.change_letter(id, change, None).await.expect("a letter");
        let both = ready(&app, id).await;
        assert_eq!((both.len(), &both[..2]), (4, &cv[..]));
        assert_eq!(names(&app.documents.of(id)).len(), 4);
        app.change_letter(id, LetterChange::Discard, None)
            .await
            .expect("no letter");
        assert_eq!(ready(&app, id).await, cv);
        assert_eq!(names(&app.documents.of(id)).len(), 2);
    }

    #[tokio::test]
    async fn a_copy_never_has_files_of_two_moments() {
        let app = sample().await;
        let ids = start(&app, 1).await;
        finish(&app, 1).await;
        app.change(&person(), None).await.expect("a name");
        let files = app.files(&ids[0], |error| panic!("{error}"));
        let sent = app.happen(&ids, Happened::Send { on: None });
        let (files, sent) = tokio::join!(files, sent);
        assert_eq!(sent.expect("it was sent").jobs[0].state, Shown::Sent);
        files.expect("the files");
        let life = app.saved_job(&ids[0]).await.expect("a job").life;
        let copy = &life.sending().expect("it was sent").copy;
        let copy = app.store.copy(copy).await.expect("a store");
        let names: Vec<String> = copy
            .expect("the copy")
            .files
            .into_iter()
            .map(|file| file.name)
            .collect();
        assert_eq!(names, ["Lucía Ferrer CV.docx", "Lucía Ferrer CV.pdf"]);
    }

    #[tokio::test]
    async fn the_app_shows_only_files_that_it_made() {
        let opened = Arc::new(std::sync::Mutex::new(Vec::new()));
        let record = Arc::clone(&opened);
        let app = sample().await.opening_with(Opener::with(move |target| {
            record.lock().expect("the list").push(target.clone());
            Ok(None)
        }));
        let id = &start(&app, 1).await[0];
        let show = async || {
            let view = app.show_files(id, |error| panic!("{error}")).await;
            view.expect("the files").files
        };
        assert!(show().await.is_empty());
        finish(&app, 1).await;
        let file = app.documents.of(id).join(&show().await[0].name);
        let opened = opened.lock().expect("the list");
        assert_eq!(*opened, [open::Target::File(file)]);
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
