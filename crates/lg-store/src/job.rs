//! The saved jobs with their postings.

use std::sync::Arc;

use jiff::Timestamp;
use lg_core::dossier::Dossier;
use lg_core::profile::Id;
use lg_jobs::job::{About, Job};
use sqlx::{FromRow, SqliteExecutor};

use crate::dossier::write_dossier;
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
}

#[derive(FromRow)]
struct ListRow {
    id: Id,
    added: i64,
    opening: String,
    about: String,
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    listed: ListRow,
    requirements: String,
    plan: String,
    posting: String,
}

impl ListRow {
    fn read(self) -> Result<ListedJob, StoreError> {
        Ok(ListedJob {
            added: Timestamp::from_millisecond(self.added)?,
            about: serde_json::from_str(&self.about)?,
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
            "SELECT id, added, opening, about FROM jobs ORDER BY added DESC, rowid DESC",
        )
        .fetch_all(&self.reader)
        .await?;
        rows.into_iter().map(ListRow::read).collect()
    }

    /// A job, or nothing when it does not exist.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a job.
    pub async fn job(&self, id: &str) -> Result<Option<SavedJob>, StoreError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT id, added, opening, about, requirements, plan, posting FROM jobs WHERE id = ?1",
        )
        .bind(id)
        .fetch_optional(&self.reader)
        .await?;
        row.map(Row::read).transpose()
    }

    /// The job with exactly this posting.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn job_with_posting(&self, posting: &str) -> Result<Option<Id>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT id FROM jobs WHERE posting = ?1 LIMIT 1")
                .bind(posting)
                .fetch_optional(&self.reader)
                .await?,
        )
    }

    /// Stores a job, new or changed. The posting of a job that is already there stays as it is.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_job(&self, saved: &SavedJob) -> Result<(), StoreError> {
        write(&self.writer, saved).await
    }

    /// Stores the profile and a job. When one of them fails, both stay as they were.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_both(&self, dossier: &Dossier, saved: &SavedJob) -> Result<(), StoreError> {
        let mut transaction = self.writer.begin().await?;
        write_dossier(&mut *transaction, dossier).await?;
        write(&mut *transaction, saved).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Deletes a job with its posting. Without the job nothing happens.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn remove_job(&self, id: &str) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM jobs WHERE id = ?1")
            .bind(id)
            .execute(&self.writer)
            .await?;
        Ok(())
    }
}

/// The posting of a job never changes, so a second time it is not written.
async fn write(database: impl SqliteExecutor<'_>, saved: &SavedJob) -> Result<(), StoreError> {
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
    .execute(database)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use jiff::civil::date;
    use lg_jobs::job::{Field, JobChange};

    use super::*;

    fn saved(id: &str, added: i64, posting: &str) -> SavedJob {
        SavedJob {
            id: id.to_owned(),
            added: Timestamp::from_millisecond(added).expect("a time"),
            opening: "Cocinera".into(),
            posting: posting.into(),
            job: Job::read(posting, date(2026, 3, 10)),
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
        store.save_job(&first).await.expect("a save");
        store.save_job(&second).await.expect("a save");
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
                .job_with_posting("Mesero\nPuebla")
                .await
                .expect("a search"),
            Some("j2".to_owned())
        );
        assert_eq!(
            store.job_with_posting("Mesero").await.expect("a search"),
            None
        );
        store.remove_job("j1").await.expect("a removal");
        assert_eq!(store.job("j1").await.expect("no job"), None);
    }

    #[tokio::test]
    async fn a_change_keeps_the_posting() {
        let store = Store::temporary().await.expect("a database");
        let mut saved = saved("j1", 1, "Cocinera\nPuebla");
        store.save_job(&saved).await.expect("a save");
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
        store.save_job(&saved).await.expect("a save");
        assert_eq!(store.job("j1").await.expect("a job"), Some(saved));
    }
}
