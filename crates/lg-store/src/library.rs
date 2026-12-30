//! The answers that the person gave to forms.

use lg_forms::answer::Library;
use sqlx::SqliteConnection;

use crate::{Store, StoreError};

impl Store {
    /// Reads the answers. Without stored ones the library is empty.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a library.
    pub async fn library(&self) -> Result<Library, StoreError> {
        let stored: Option<String> = sqlx::query_scalar("SELECT value FROM library")
            .fetch_optional(&self.reader)
            .await?;
        match stored {
            Some(text) => Ok(serde_json::from_str(&text)?),
            None => Ok(Library::default()),
        }
    }
}

pub(crate) async fn write_library(
    database: &mut SqliteConnection,
    library: &Library,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO library (id, value) VALUES (1, ?1) \
         ON CONFLICT (id) DO UPDATE SET value = excluded.value",
    )
    .bind(serde_json::to_string(library)?)
    .execute(database)
    .await?;
    Ok(())
}
