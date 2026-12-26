//! The saved jobs with their postings, and the application to each one.

use std::sync::Arc;

use jiff::Timestamp;
use lg_core::journal::Journal;
use lg_core::letter::Letter;
use lg_core::life::Life;
use lg_core::profile::Id;
use lg_core::reminder::Reminder;
use lg_forms::form::Form;
use lg_jobs::job::{About, Job};
use lg_jobs::plan::Plan;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqliteConnection};

use crate::{Store, StoreError};

/// A job as it is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedJob {
    /// It is unique in the database.
    pub id: Id,
    /// When the person saved it.
    pub added: Timestamp,
    /// The first words of the posting.
    pub opening: Arc<str>,
    /// The text of the posting. It never changes.
    pub posting: Arc<str>,
    /// What is known about the job.
    pub job: Job,
    /// Where the application is. [`Write::Job`] stores it only for a new job, so an old copy of a job that comes back
    /// never moves the application. [`Write::Life`] changes it.
    pub life: Life,
    /// When the app reminds the person of it. As with the form, [`Write::Reminder`] changes it.
    pub reminder: Reminder,
    /// The files that the app made.
    pub files: Option<Files>,
    /// The form with the answers of the person. [`Write::Job`] stores it only for a new job, and [`Write::Form`] changes it.
    pub form: Form,
    /// The notes and the contacts. As with the form, [`Write::Journal`] changes them.
    pub journal: Journal,
    /// The letter. As with the form, [`Write::Letter`] changes it.
    pub letter: Letter,
}

impl SavedJob {
    /// What a list needs of it.
    #[must_use]
    pub fn listed(&self) -> ListedJob {
        ListedJob {
            id: self.id.clone(),
            added: self.added,
            opening: self.opening.to_string(),
            about: self.job.about.clone(),
            life: self.life.clone(),
            reminder: self.reminder,
        }
    }
}

/// The files that the app made for a job. They are in the folder of the job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    /// What the CV was made from. Another value now means that its files are old.
    pub source: String,
    /// The names of the files of the CV, without the folder.
    pub names: Vec<String>,
    /// The files of the letter, when there was one.
    #[serde(default)]
    pub letter: Option<LetterFiles>,
}

impl Files {
    /// The names of all files, those of the CV first.
    pub fn all_names(&self) -> impl Iterator<Item = &String> {
        let letter = self.letter.iter().flat_map(|letter| &letter.names);
        self.names.iter().chain(letter)
    }
}

/// The files of a letter. They get old on their own, so a change of the letter never makes the CV again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetterFiles {
    /// What they were made from.
    pub source: String,
    /// Their names, without the folder.
    pub names: Vec<String>,
}

/// A job in a list, without its requirements and its posting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedJob {
    /// It is unique in the database.
    pub id: Id,
    /// When the person saved it.
    pub added: Timestamp,
    /// The first words of the posting.
    pub opening: String,
    /// The fields.
    pub about: About,
    /// Where the application is.
    pub life: Life,
    /// When the app reminds the person of it.
    pub reminder: Reminder,
}

/// An application whose documents are ready and that the person did not send yet, with everything that decides its
/// open questions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedJob {
    /// The name of the job.
    pub id: Id,
    /// The fields of the job.
    pub about: About,
    /// Where the application is.
    pub life: Life,
    /// The posting.
    pub posting: String,
    /// What the person decided about the documents.
    pub plan: Plan,
    /// The form.
    pub form: Form,
    /// The letter.
    pub letter: Letter,
}

#[derive(FromRow)]
struct ListRow {
    id: Id,
    added: i64,
    opening: String,
    about: String,
    life: String,
    reminder: Option<String>,
}

#[derive(FromRow)]
struct JournalRow {
    #[sqlx(flatten)]
    listed: ListRow,
    journal: Option<String>,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    listed: ListRow,
    files: Option<String>,
    form: Option<String>,
    letter: Option<String>,
    journal: Option<String>,
    requirements: String,
    plan: String,
    posting: String,
}

#[derive(FromRow)]
struct PreparedRow {
    id: Id,
    about: String,
    life: String,
    posting: String,
    plan: String,
    form: Option<String>,
    letter: Option<String>,
}

impl PreparedRow {
    fn read(self) -> Result<PreparedJob, StoreError> {
        Ok(PreparedJob {
            id: self.id,
            about: serde_json::from_str(&self.about)?,
            life: serde_json::from_str(&self.life)?,
            posting: self.posting,
            plan: serde_json::from_str(&self.plan)?,
            form: read(self.form.as_deref())?,
            letter: read(self.letter.as_deref())?,
        })
    }
}

impl ListRow {
    fn read(self) -> Result<ListedJob, StoreError> {
        Ok(ListedJob {
            added: Timestamp::from_millisecond(self.added)?,
            about: serde_json::from_str(&self.about)?,
            life: serde_json::from_str(&self.life)?,
            reminder: read(self.reminder.as_deref())?,
            id: self.id,
            opening: self.opening,
        })
    }
}

impl Row {
    fn read(self) -> Result<SavedJob, StoreError> {
        let listed = self.listed.read()?;
        Ok(SavedJob {
            id: listed.id,
            added: listed.added,
            opening: listed.opening.into(),
            posting: self.posting.into(),
            job: Job {
                about: listed.about,
                requirements: serde_json::from_str(&self.requirements)?,
                plan: serde_json::from_str(&self.plan)?,
            },
            life: listed.life,
            reminder: listed.reminder,
            files: self
                .files
                .map(|files| serde_json::from_str(&files))
                .transpose()?,
            form: read(self.form.as_deref())?,
            letter: read(self.letter.as_deref())?,
            journal: read(self.journal.as_deref())?,
        })
    }
}

impl Store {
    /// All jobs, the last one that was saved first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a job.
    pub async fn jobs(&self) -> Result<Vec<ListedJob>, StoreError> {
        let rows: Vec<ListRow> = sqlx::query_as(
            "SELECT id, added, opening, about, life, reminder FROM jobs JOIN applications ON job = id \
             ORDER BY added DESC, jobs.rowid DESC",
        )
        .fetch_all(&self.reader)
        .await?;
        rows.into_iter().map(ListRow::read).collect()
    }

    /// All jobs in the order of [`Store::jobs`], each one with its notes and contacts.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a job.
    pub async fn jobs_with_journals(&self) -> Result<Vec<(ListedJob, Journal)>, StoreError> {
        let rows: Vec<JournalRow> = sqlx::query_as(
            "SELECT id, added, opening, about, life, reminder, journal \
             FROM jobs JOIN applications ON job = id ORDER BY added DESC, jobs.rowid DESC",
        )
        .fetch_all(&self.reader)
        .await?;
        rows.into_iter()
            .map(|row| Ok((row.listed.read()?, read(row.journal.as_deref())?)))
            .collect()
    }

    /// A job, or nothing when it does not exist.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a job.
    pub async fn job(&self, id: &str) -> Result<Option<SavedJob>, StoreError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT id, added, opening, about, life, reminder, files, form, letter, journal, requirements, plan, posting \
             FROM jobs JOIN applications ON job = id WHERE id = ?1",
        )
        .bind(id)
        .fetch_optional(&self.reader)
        .await?;
        row.map(Row::read).transpose()
    }

    /// The jobs with exactly this posting, the first that was saved first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn jobs_with_posting(&self, posting: &str) -> Result<Vec<Id>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT id FROM jobs WHERE posting = ?1 ORDER BY added, rowid")
                .bind(posting)
                .fetch_all(&self.reader)
                .await?,
        )
    }

    /// The applications that are prepared and not closed, the last job that was saved first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a job.
    pub async fn prepared_jobs(&self) -> Result<Vec<PreparedJob>, StoreError> {
        let rows: Vec<PreparedRow> = sqlx::query_as(
            "SELECT id, about, life, posting, plan, form, letter FROM jobs JOIN applications ON job = id \
             WHERE life ->> '$.stage.stage' = 'prepared' AND life ->> '$.closed' IS NULL \
             ORDER BY added DESC, jobs.rowid DESC",
        )
        .fetch_all(&self.reader)
        .await?;
        rows.into_iter().map(PreparedRow::read).collect()
    }

    /// The jobs whose documents the app still has to make, the first one that was saved first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn jobs_to_prepare(&self) -> Result<Vec<Id>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM jobs JOIN applications ON job = id \
             WHERE life ->> '$.stage.stage' = 'preparing' ORDER BY added, jobs.rowid",
        )
        .fetch_all(&self.reader)
        .await?)
    }

    /// The applications that were sent and did not end, the last job that was saved first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a job.
    pub async fn sent_jobs(&self) -> Result<Vec<ListedJob>, StoreError> {
        let rows: Vec<ListRow> = sqlx::query_as(
            "SELECT id, added, opening, about, life, reminder FROM jobs JOIN applications ON job = id \
             WHERE life ->> '$.stage.stage' IN ('sent', 'talking') AND life ->> '$.closed' IS NULL \
             ORDER BY added DESC, jobs.rowid DESC",
        )
        .fetch_all(&self.reader)
        .await?;
        rows.into_iter().map(ListRow::read).collect()
    }

    /// Stores that the documents were made, if the application still waits for them or has some. Gives whether it did.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn finish(
        &self,
        id: &str,
        life: &Life,
        files: Option<&Files>,
    ) -> Result<bool, StoreError> {
        let files = files.map(serde_json::to_string).transpose()?;
        let done = sqlx::query(
            "UPDATE applications SET life = ?2, files = coalesce(?3, files) \
             WHERE job = ?1 AND life ->> '$.stage.stage' IN ('preparing', 'prepared') \
             AND life ->> '$.closed' IS NULL",
        )
        .bind(id)
        .bind(serde_json::to_string(life)?)
        .bind(files)
        .execute(&self.writer)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// What nobody touched, such as a form without answers, is nothing in the database.
fn read<T: Default + DeserializeOwned>(stored: Option<&str>) -> Result<T, StoreError> {
    Ok(stored
        .map(serde_json::from_str)
        .transpose()?
        .unwrap_or_default())
}

fn text<T: Default + PartialEq + Serialize>(value: &T) -> Result<Option<String>, StoreError> {
    Ok((*value != T::default())
        .then(|| serde_json::to_string(value))
        .transpose()?)
}

/// The posting of a job never changes, so a second time it is not written. Its application has a write of its own.
pub(crate) async fn write_job(
    database: &mut SqliteConnection,
    saved: &SavedJob,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO jobs (id, added, opening, about, requirements, plan, posting) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT (id) DO UPDATE SET about = excluded.about, requirements = excluded.requirements, \
         plan = excluded.plan",
    )
    .bind(&saved.id)
    .bind(saved.added.as_millisecond())
    .bind(&*saved.opening)
    .bind(serde_json::to_string(&saved.job.about)?)
    .bind(serde_json::to_string(&saved.job.requirements)?)
    .bind(serde_json::to_string(&saved.job.plan)?)
    .bind(&*saved.posting)
    .execute(&mut *database)
    .await?;
    let files = saved
        .files
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    sqlx::query(
        "INSERT INTO applications (job, life, files, form, letter, reminder, journal) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT (job) DO NOTHING",
    )
    .bind(&saved.id)
    .bind(serde_json::to_string(&saved.life)?)
    .bind(files)
    .bind(text(&saved.form)?)
    .bind(text(&saved.letter)?)
    .bind(text(&saved.reminder)?)
    .bind(text(&saved.journal)?)
    .execute(database)
    .await?;
    Ok(())
}

pub(crate) async fn write_life(
    database: &mut SqliteConnection,
    id: &str,
    life: &Life,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE applications SET life = ?2 WHERE job = ?1")
        .bind(id)
        .bind(serde_json::to_string(life)?)
        .execute(database)
        .await?;
    Ok(())
}

pub(crate) async fn write_form(
    database: &mut SqliteConnection,
    id: &str,
    form: &Form,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE applications SET form = ?2 WHERE job = ?1")
        .bind(id)
        .bind(text(form)?)
        .execute(database)
        .await?;
    Ok(())
}

pub(crate) async fn write_letter(
    database: &mut SqliteConnection,
    id: &str,
    letter: &Letter,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE applications SET letter = ?2 WHERE job = ?1")
        .bind(id)
        .bind(text(letter)?)
        .execute(database)
        .await?;
    Ok(())
}

pub(crate) async fn write_reminder(
    database: &mut SqliteConnection,
    id: &str,
    reminder: Reminder,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE applications SET reminder = ?2 WHERE job = ?1")
        .bind(id)
        .bind(text(&reminder)?)
        .execute(database)
        .await?;
    Ok(())
}

pub(crate) async fn write_files(
    database: &mut SqliteConnection,
    id: &str,
    files: &Files,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE applications SET files = ?2 WHERE job = ?1")
        .bind(id)
        .bind(serde_json::to_string(files)?)
        .execute(database)
        .await?;
    Ok(())
}

pub(crate) async fn write_journal(
    database: &mut SqliteConnection,
    id: &str,
    journal: &Journal,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE applications SET journal = ?2 WHERE job = ?1")
        .bind(id)
        .bind(text(journal)?)
        .execute(database)
        .await?;
    Ok(())
}

/// Without the job nothing happens. Its application goes with it.
pub(crate) async fn delete_job(
    database: &mut SqliteConnection,
    id: &str,
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM jobs WHERE id = ?1")
        .bind(id)
        .execute(database)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use jiff::civil::date;
    use lg_core::journal::JournalChange;
    use lg_core::language::{Language, Words};
    use lg_core::letter::{Paragraph, Part, Place};
    use lg_core::life::{Closed, Event, Outcome, Sending, Stage};
    use lg_forms::answer::{Library, Saved, Value};
    use lg_forms::form::Given;
    use lg_forms::kind::{Kind, Question};
    use lg_jobs::job::{Field, JobChange};

    use super::*;
    use crate::{CopiedFile, Copy, Sent, Write};

    fn saved(id: &str, added: i64, posting: &str) -> SavedJob {
        SavedJob {
            id: id.to_owned(),
            added: Timestamp::from_millisecond(added).expect("a time"),
            opening: "Cocinera".into(),
            posting: posting.into(),
            job: Job::read(posting, date(2026, 3, 10)),
            life: Life::default(),
            reminder: Reminder::default(),
            journal: Journal::default(),
            files: None,
            form: Form::default(),
            letter: Letter::default(),
        }
    }

    #[tokio::test]
    async fn a_job_comes_back_as_it_was_stored() {
        let store = Store::temporary().await.expect("a database");
        let first = saved(
            "j1",
            1,
            "Cocinera 👩‍🍳\nPuebla\n\nRequisitos:\n- 2 años de experiencia",
        );
        let second = saved("j2", 2, "Mesero\nPuebla");
        store
            .write(&[Write::Job(&first), Write::Job(&second)])
            .await
            .expect("a save");
        assert_eq!(store.job("j1").await.expect("a job"), Some(first.clone()));
        let names: Vec<Id> = store
            .jobs()
            .await
            .expect("the jobs")
            .into_iter()
            .map(|listed| listed.id)
            .collect();
        assert_eq!(names, ["j2", "j1"]);
        assert_eq!(
            store
                .jobs_with_posting("Mesero\nPuebla")
                .await
                .expect("a search"),
            ["j2"]
        );
        assert!(
            store
                .jobs_with_posting("Mesero")
                .await
                .expect("a search")
                .is_empty()
        );
        store
            .write(&[Write::NoJob(&first.id)])
            .await
            .expect("a removal");
        assert_eq!(store.job("j1").await.expect("no job"), None);
    }

    #[tokio::test]
    async fn a_change_keeps_the_posting() {
        let store = Store::temporary().await.expect("a database");
        let mut saved = saved("j1", 1, "Cocinera\nPuebla");
        store.write(&[Write::Job(&saved)]).await.expect("a save");
        saved.job = saved
            .job
            .changed(
                &saved.posting,
                &[JobChange::Write {
                    field: Field::Company,
                    text: "Casa Nube".to_owned(),
                }],
                |_, _| BTreeSet::new(),
            )
            .expect("a change");
        store.write(&[Write::Job(&saved)]).await.expect("a save");
        assert_eq!(store.job("j1").await.expect("a job"), Some(saved));
    }

    fn files() -> Files {
        Files {
            source: "a1".to_owned(),
            names: vec!["Lucía Ferrer CV.pdf".to_owned()],
            letter: None,
        }
    }

    fn sent() -> Life {
        Life::default()
            .next(Event::Send(Sending {
                on: date(2026, 3, 10),
                copy: "c1".to_owned(),
            }))
            .expect("a sending")
    }

    #[tokio::test]
    async fn an_old_copy_of_a_job_never_moves_its_application() {
        let store = Store::temporary().await.expect("a database");
        let mut saved = saved("j1", 1, "Cocinera\nPuebla");
        let write = [Write::Job(&saved)];
        store.write(&write).await.expect("a save");
        let life = sent();
        store
            .write(&[Write::Life(&saved.id, &life)])
            .await
            .expect("a sending");
        store.write(&write).await.expect("the old copy");
        saved.life = life;
        assert_eq!(store.job("j1").await.expect("a job"), Some(saved.clone()));
        // A job that was deleted comes back with everything.
        store
            .write(&[Write::NoJob(&saved.id)])
            .await
            .expect("a removal");
        store.write(&[Write::Job(&saved)]).await.expect("an undo");
        assert_eq!(store.job("j1").await.expect("a job"), Some(saved));
    }

    #[tokio::test]
    async fn what_an_application_has_beside_its_job_has_its_own_writes() {
        let store = Store::temporary().await.expect("a database");
        let mut saved = saved("j1", 1, "Cocinera\nPuebla");
        store.write(&[Write::Job(&saved)]).await.expect("a save");
        let old = saved.clone();
        saved.form.answers.country = Some("MX".to_owned());
        saved.form.answers.given.insert(
            "k1".to_owned(),
            Given::Library {
                id: "a1".to_owned(),
            },
        );
        saved.letter.facts = Some(vec!["f1".to_owned()]);
        saved.journal = Journal::default()
            .changed(JournalChange::WriteNotes {
                text: "Preguntar por el horario.".to_owned(),
            })
            .expect("a note");
        saved.reminder = Reminder::On {
            day: date(2026, 4, 2),
        };
        saved.letter.parts.insert(
            Place::Opening,
            Part::Kept {
                id: "p1".to_owned(),
            },
        );
        let library = Library {
            answers: vec![Saved {
                id: "a1".to_owned(),
                kind: Kind::Travel,
                country: None,
                question: Question::default(),
                value: Value::Text {
                    text: "Sí 👍".to_owned(),
                },
                on: date(2026, 3, 10),
                part_of: None,
            }],
            paragraphs: vec![Paragraph {
                id: "p1".to_owned(),
                place: Place::Opening,
                words: Words::one(Language::Es, "Cocino desde niña."),
                on: date(2026, 3, 10),
            }],
        };
        store
            .write(&[
                Write::Form(&saved.id, &saved.form),
                Write::Letter(&saved.id, &saved.letter),
                Write::Reminder(&saved.id, saved.reminder),
                Write::Journal(&saved.id, &saved.journal),
                Write::Library(&library),
            ])
            .await
            .expect("the answers");
        assert_eq!(store.library().await.expect("a library"), library);
        // An old copy of the job does not take the answers and the letter away.
        store
            .write(&[Write::Job(&old)])
            .await
            .expect("the old copy");
        assert_eq!(store.job("j1").await.expect("a job"), Some(saved.clone()));
        assert!(store.prepared_jobs().await.expect("the jobs").is_empty());
        let ready = Life::default()
            .next(Event::Prepare)
            .and_then(|life| life.next(Event::Finish(None)))
            .expect("an end");
        store
            .write(&[Write::Life(&saved.id, &ready)])
            .await
            .expect("a life");
        let prepared = store.prepared_jobs().await.expect("the jobs");
        assert_eq!(prepared.len(), 1);
        assert_eq!(prepared[0].form, saved.form);
        assert_eq!(prepared[0].letter, saved.letter);
        assert_eq!(prepared[0].plan, saved.job.plan);
        // A job that was deleted comes back with both.
        saved.life = ready;
        for write in [Write::NoJob(&saved.id), Write::Job(&saved)] {
            store.write(&[write]).await.expect("a removal and an undo");
        }
        assert_eq!(store.job("j1").await.expect("a job"), Some(saved));
    }

    #[tokio::test]
    async fn only_an_application_that_is_not_sent_gets_documents() {
        let store = Store::temporary().await.expect("a database");
        let waits = Life::default().next(Event::Prepare).expect("a start");
        let mut saved = saved("j1", 1, "Cocinera\nPuebla");
        saved.life = waits.clone();
        store.write(&[Write::Job(&saved)]).await.expect("a save");
        assert_eq!(store.jobs_to_prepare().await.expect("the jobs"), ["j1"]);
        let ready = waits.next(Event::Finish(None)).expect("an end");
        let files = files();
        let finished = store.finish("j1", &ready, Some(&files)).await;
        assert!(finished.expect("an end"));
        assert!(store.jobs_to_prepare().await.expect("the jobs").is_empty());
        let now = store.job("j1").await.expect("a read").expect("the job");
        assert_eq!((now.life, now.files), (ready.clone(), Some(files.clone())));
        // The files of an application that is ready can be made again, and not the ones that were sent.
        let again = store.finish("j1", &ready, Some(&files)).await;
        assert!(again.expect("new files"));
        store
            .write(&[Write::Life(&saved.id, &sent())])
            .await
            .expect("it was sent");
        let late = store.finish("j1", &ready, Some(&files)).await;
        assert!(!late.expect("no change"));
        // A failure keeps the files that are still in the folder.
        store
            .write(&[Write::Life(&saved.id, &waits)])
            .await
            .expect("a second start");
        assert!(store.finish("j1", &ready, None).await.expect("an end"));
        let now = store.job("j1").await.expect("a read").expect("the job");
        assert_eq!(now.files, Some(files));
    }

    #[tokio::test]
    async fn what_was_sent_stays_until_no_application_names_it() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("labor.sqlite");
        let store = Store::open(&path).await.expect("a database");
        let saved = saved("j1", 1, "Cocinera\nPuebla");
        let copy = |id: &str| Copy {
            id: id.to_owned(),
            content: Sent {
                about: saved.job.about.clone(),
                posting: saved.posting.to_string(),
                letter: None,
                answers: Vec::new(),
                has_old_files: false,
            },
            files: vec![CopiedFile {
                name: "Lucía Ferrer CV.pdf".to_owned(),
                bytes: vec![0, 1, 255],
            }],
        };
        let life = sent();
        let talking = life.next(Event::Talk).expect("an answer");
        let closed = talking
            .next(Event::Close(Closed {
                outcome: Outcome::Rejected,
                on: date(2026, 4, 1),
            }))
            .expect("an end");
        store
            .write(&[
                Write::Job(&saved),
                Write::Copy(&copy("c1")),
                Write::Copy(&copy("c2")),
                Write::Life(&saved.id, &closed),
            ])
            .await
            .expect("a save");
        store.close().await;

        let store = Store::open(&path).await.expect("the same database");
        store.forget_copies().await.expect("a cleaning");
        assert_eq!(store.copy("c1").await.expect("a read"), Some(copy("c1")));
        assert_eq!(store.copy("c2").await.expect("a read"), None);
        store
            .write(&[Write::NoJob(&saved.id)])
            .await
            .expect("a removal");
        store.forget_copies().await.expect("a cleaning");
        assert_eq!(store.copy("c1").await.expect("a read"), None);
    }

    #[tokio::test]
    async fn a_step_that_fails_in_the_middle_changes_nothing() {
        let store = Store::temporary().await.expect("a database");
        let saved = saved("j1", 1, "Cocinera\nPuebla");
        let copy = Copy {
            id: "c1".to_owned(),
            content: Sent {
                about: saved.job.about.clone(),
                posting: String::new(),
                letter: None,
                answers: Vec::new(),
                has_old_files: false,
            },
            files: Vec::new(),
        };
        store.write(&[Write::Job(&saved)]).await.expect("a save");
        let life = sent();
        let twice = [
            Write::Life(&saved.id, &life),
            Write::Copy(&copy),
            Write::Copy(&copy),
        ];
        assert!(store.write(&twice).await.is_err());
        let now = store.job("j1").await.expect("a read").expect("the job");
        assert_eq!(now.life.stage, Stage::Saved);
        assert_eq!(store.copy("c1").await.expect("a read"), None);
    }
}
