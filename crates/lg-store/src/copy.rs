//! Exact copies of what the person sent. They are written once and never change.

use lg_core::profile::Id;
use lg_jobs::job::About;
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

use crate::{Store, StoreError};

/// What was sent to one job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    /// It is unique in the database.
    pub id: Id,
    /// Everything that is not a file.
    pub content: Sent,
    /// The files as they were on the disk.
    pub files: Vec<CopiedFile>,
}

/// What was sent, without the files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sent {
    /// The fields of the job on that day.
    pub about: About,
    /// The posting.
    pub posting: String,
    /// What the app wrote or proposed as ready, in the words of that day.
    #[serde(default)]
    pub answers: Vec<SentAnswer>,
    /// The text of the letter, when it was ready.
    #[serde(default)]
    pub letter: Option<String>,
    /// Whether the documents changed after the files were made, so the files say something older.
    #[serde(default)]
    pub has_old_files: bool,
}

/// One question of the form with its answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentAnswer {
    /// The title above the question.
    pub section: String,
    /// The question.
    pub question: String,
    /// The answer.
    pub answer: String,
}

/// One file of a copy.
#[derive(Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CopiedFile {
    /// Its name, without a folder.
    pub name: String,
    /// Its content.
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for CopiedFile {
    /// A file is private, so only its size is visible.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "CopiedFile({} bytes)", self.bytes.len())
    }
}

impl Store {
    /// A copy, or nothing when it does not exist.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a copy.
    pub async fn copy(&self, id: &str) -> Result<Option<Copy>, StoreError> {
        let content: Option<String> =
            sqlx::query_scalar("SELECT content FROM copies WHERE id = ?1")
                .bind(id)
                .fetch_optional(&self.reader)
                .await?;
        let Some(content) = content else {
            return Ok(None);
        };
        let files =
            sqlx::query_as("SELECT name, bytes FROM copy_files WHERE copy = ?1 ORDER BY name")
                .bind(id)
                .fetch_all(&self.reader)
                .await?;
        Ok(Some(Copy {
            id: id.to_owned(),
            content: serde_json::from_str(&content)?,
            files,
        }))
    }

    /// Deletes the copies that no application names. An undo can need them, so this happens only when the app starts.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn forget_copies(&self) -> Result<(), StoreError> {
        sqlx::query(
            "DELETE FROM copies WHERE id NOT IN \
             (SELECT life ->> '$.stage.copy' FROM applications WHERE life ->> '$.stage.copy' IS NOT NULL)",
        )
        .execute(&self.writer)
        .await?;
        Ok(())
    }
}

pub(crate) async fn write_copy(
    database: &mut SqliteConnection,
    copy: &Copy,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO copies (id, content) VALUES (?1, ?2)")
        .bind(&copy.id)
        .bind(serde_json::to_string(&copy.content)?)
        .execute(&mut *database)
        .await?;
    for file in &copy.files {
        sqlx::query("INSERT INTO copy_files (copy, name, bytes) VALUES (?1, ?2, ?3)")
            .bind(&copy.id)
            .bind(&file.name)
            .bind(&file.bytes)
            .execute(&mut *database)
            .await?;
    }
    Ok(())
}
