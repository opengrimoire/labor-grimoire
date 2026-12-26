//! What the person sent, as the copy of that day has it. Nothing here comes from the documents of today.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use lg_core::change::ChangeError;
use lg_core::life::Life;
use lg_document::model::Kind;
use lg_store::{Copy, SentAnswer, StoreError};
use serde::Serialize;

use crate::cv_file::{UNFINISHED, named, replace};
use crate::folder::create_private;
use crate::{App, AppError, FileKind, ReadyFile};

/// The folder in the one of a job that has the files of the copy. The files that the app makes stay beside it, so a step
/// back finds them as they were.
pub(crate) const SENT: &str = "sent";

/// What was sent to one job. The row of the job has the day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SentView {
    /// The files, with the CV first. There are none when the person sent it without the app.
    pub files: Vec<ReadyFile>,
    /// The text of the CV, one line for each paragraph. Nothing when no file has a text that the app can read.
    pub cv: Option<String>,
    /// The text of the letter.
    pub letter: Option<String>,
    /// The answers that were ready.
    pub answers: Vec<SentAnswer>,
    /// Whether the files are from before a change that the person made until that day.
    pub has_old_files: bool,
}

impl App {
    /// What was sent to a job.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, nothing was sent to it, or the copy is gone or cannot be read.
    pub async fn sent(&self, id: &str) -> Result<SentView, AppError> {
        let life = self.saved_job(id).await?.life;
        let copy = self.sent_copy(&life).await?.ok_or(ChangeError::Unfit)?;
        let files = files_of(&copy);
        let cv = self.text_of(&copy).await;
        Ok(SentView {
            files,
            cv,
            letter: copy.content.letter,
            answers: copy.content.answers,
            has_old_files: copy.content.has_old_files,
        })
    }

    /// The text of the CV that was sent. The DOCX has whole paragraphs, so the PDF is only for when it is missing. A
    /// copy can come from a backup of someone else, so the process that reads files reads this one too.
    async fn text_of(&self, copy: &Copy) -> Option<String> {
        for kind in [FileKind::Docx, FileKind::Pdf] {
            let is_it = |name: &str| named(name) == Some((Kind::Cv, kind));
            let Some(file) = copy.files.iter().find(|file| is_it(&file.name)) else {
                continue;
            };
            // The page says that it has no text to show, and still gives the file.
            if let Ok(read) = self.reader.read(&file.bytes).await {
                return Some(read.lines.join("\n"));
            }
        }
        None
    }

    /// The copy of an application that was sent, or nothing before that. A copy that is gone is an error, because the
    /// documents of today can say something else.
    pub(crate) async fn sent_copy(&self, life: &Life) -> Result<Option<Copy>, AppError> {
        let Some(sending) = life.sending() else {
            return Ok(None);
        };
        let copy = self.store.copy(&sending.copy).await?;
        let gone = || StoreError::Damaged("the copy of an application is gone".to_owned());
        Ok(Some(copy.ok_or_else(gone)?))
    }
}

/// The files of a copy with what each one is, the CV first and the PDF before the DOCX.
pub(crate) fn files_of(copy: &Copy) -> Vec<ReadyFile> {
    let mut files: Vec<ReadyFile> = copy
        .files
        .iter()
        .filter_map(|file| {
            let (document, kind) = named(&file.name)?;
            Some(ReadyFile {
                name: file.name.clone(),
                document,
                kind,
            })
        })
        .collect();
    files.sort_by_key(|file| (file.document == Kind::Letter, file.kind == FileKind::Docx));
    files
}

/// Makes a folder have the files of a copy, as they were sent. It removes only files with a name that the app gives.
pub(crate) fn lay_out(folder: &Path, copy: &Copy) -> io::Result<()> {
    create_private(folder)?;
    let names: BTreeSet<&str> = copy.files.iter().map(|file| file.name.as_str()).collect();
    for file in std::fs::read_dir(folder)? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        let is_ours = named(&name).is_some() || name.starts_with(UNFINISHED);
        if is_ours && !names.contains(name.as_ref()) && file.file_type()?.is_file() {
            std::fs::remove_file(file.path())?;
        }
    }
    for file in &copy.files {
        // A name from the database never leads out of the folder, and never makes another type of file.
        let is_plain = Path::new(&file.name).file_name() == Some(file.name.as_ref());
        if !is_plain || named(&file.name).is_none() {
            return Err(io::ErrorKind::InvalidFilename.into());
        }
        let path = folder.join(&file.name);
        if !std::fs::read(&path).is_ok_and(|bytes| bytes == file.bytes) {
            replace(&path, &file.bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::{Arc, Mutex};

    use jiff::civil::date;
    use lg_core::change::Change;
    use lg_core::dossier::Detail;
    use lg_core::profile::Id;

    use super::*;
    use crate::open::Target;
    use crate::{Happened, NotKept, Opener};

    const POSTING: &str = "Cocinera\n\nRequisitos:\n- Cocina de línea\n";

    async fn name(app: &App, name: &str) {
        let change = Change::WriteDetail {
            detail: Detail::Name,
            text: name.to_owned(),
        };
        app.change(&[change], None).await.expect("a name");
    }

    async fn prepare(app: &App, id: &Id) {
        happen(app, id, Happened::Prepare).await;
        let made = app.make(id, true, &|error: &AppError| panic!("{error}"));
        assert!(made.await.expect("the files"));
    }

    async fn happen(app: &App, id: &Id, happened: Happened) {
        let ids = std::slice::from_ref(id);
        app.happen(ids, happened).await.expect("an event");
    }

    /// An app with one job, and the files that it asked the system to show.
    async fn app() -> (App, Id, Arc<Mutex<Vec<Target>>>) {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&opened);
        let app = App::temporary(None)
            .await
            .expect("an app")
            .opening_with(Opener::with(move |target| {
                record.lock().expect("the list").push(target.clone());
                Ok(None)
            }));
        name(&app, "Lucía Ferrer").await;
        let id = app.add_job(POSTING).await.expect("a job").view.row.id;
        (app, id, opened)
    }

    fn names(view: &[ReadyFile]) -> Vec<&str> {
        view.iter().map(|file| file.name.as_str()).collect()
    }

    #[tokio::test]
    async fn the_page_of_a_sent_job_shows_the_copy() {
        let (app, id, opened) = app().await;
        assert!(app.sent(&id).await.is_err());
        prepare(&app, &id).await;
        let live = app.documents.of(&id);
        let pdf = fs::read(live.join("Lucía Ferrer CV.pdf")).expect("a PDF");
        happen(&app, &id, Happened::Send { on: None }).await;
        let sent = app.sent(&id).await.expect("the copy");

        assert_eq!(
            names(&sent.files),
            ["Lucía Ferrer CV.pdf", "Lucía Ferrer CV.docx"]
        );

        // A mistake, new files with another name, and the first sending again.
        happen(&app, &id, Happened::Back).await;
        name(&app, "Lucía Ferrer Montes").await;
        let now = app.files(&id, |error| panic!("{error}")).await;
        let now = now.expect("new files").files;
        assert_eq!(now[0].name, "Lucía Ferrer Montes CV.pdf");
        assert!(!live.join("Lucía Ferrer CV.pdf").exists());
        app.undo().await.expect("the name");
        app.undo().await.expect("the sending");
        assert_eq!(app.sent(&id).await.expect("the copy"), sent);

        let folder = live.join(SENT);
        let show = async || {
            let view = app.show_files(&id, |error| panic!("{error}")).await;
            view.expect("the files").files
        };
        assert_eq!(show().await, sent.files);
        let first = folder.join("Lucía Ferrer CV.pdf");
        assert_eq!(fs::read(&first).expect("the PDF"), pdf);
        assert_eq!(
            *opened.lock().expect("the list"),
            [Target::File(first.clone())]
        );

        // The folder has the copy again after somebody changed it, and a file of the person stays.
        fs::write(&first, b"other").expect("a change");
        fs::write(folder.join("Otra CV.pdf"), b"old").expect("an old file");
        fs::write(folder.join("notes.txt"), b"mine").expect("a file of the person");
        show().await;
        assert_eq!(fs::read(&first).expect("the PDF"), pdf);
        assert!(!folder.join("Otra CV.pdf").exists());
        assert!(folder.join("notes.txt").exists());
    }

    #[tokio::test]
    async fn a_job_that_was_sent_from_the_list_has_no_files() {
        let (app, id, opened) = app().await;
        happen(&app, &id, Happened::Send { on: None }).await;
        let sent = app.sent(&id).await.expect("the copy");
        assert_eq!((sent.files.len(), sent.cv), (0, None));
        let view = app.show_files(&id, |error| panic!("{error}")).await;
        assert!(view.expect("no files").files.is_empty());
        assert!(opened.lock().expect("the list").is_empty());
    }

    #[tokio::test]
    async fn a_copy_that_is_gone_is_never_the_documents_of_today() {
        let (app, id, _) = app().await;
        prepare(&app, &id).await;
        happen(&app, &id, Happened::Send { on: None }).await;
        // The first step of the session made the copy, so nothing but this can lose it.
        let mut life = app.saved_job(&id).await.expect("a job").life;
        life.stage = lg_core::life::Stage::Sent(lg_core::life::Sending {
            on: date(2026, 3, 10),
            copy: "gone".to_owned(),
        });
        let write = lg_store::Write::Life(&id, &life);
        app.store.write(&[write]).await.expect("a life");
        let error = app.sent(&id).await.expect_err("no copy");
        assert_eq!(NotKept::from(&error), NotKept::Damaged);
        let files = app.files(&id, |error| panic!("{error}")).await;
        assert!(files.is_err());
    }

    #[test]
    fn only_names_that_the_app_gives_reach_the_folder() {
        let place = tempfile::tempdir().expect("a folder");
        let folder = place.path().join(SENT);
        for name in [
            "../Ana CV.pdf",
            "/Ana CV.pdf",
            "a/Ana CV.pdf",
            "..",
            "Ana CV.pdf.exe",
            "Ana CV.desktop",
            "Ana.pdf",
        ] {
            let copy = Copy {
                id: "c1".to_owned(),
                content: lg_store::Sent {
                    about: lg_jobs::job::Job::read(POSTING, date(2026, 3, 10)).about,
                    posting: String::new(),
                    answers: Vec::new(),
                    letter: None,
                    has_old_files: false,
                },
                files: vec![lg_store::CopiedFile {
                    name: name.to_owned(),
                    bytes: b"x".to_vec(),
                }],
            };
            assert!(lay_out(&folder, &copy).is_err(), "{name}");
        }
        assert_eq!(fs::read_dir(place.path()).expect("the folder").count(), 1);
    }
}
