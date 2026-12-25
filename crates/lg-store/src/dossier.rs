//! The profile of the person with its open reviews.

use lg_core::dossier::Dossier;

use sqlx::SqliteExecutor;

use crate::{Store, StoreError};

impl Store {
    /// Reads the profile. Without a stored one it is empty.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a profile.
    pub async fn dossier(&self) -> Result<Dossier, StoreError> {
        let stored: Option<String> = sqlx::query_scalar("SELECT value FROM dossier")
            .fetch_optional(&self.reader)
            .await?;
        match stored {
            Some(text) => Ok(serde_json::from_str(&text)?),
            None => Ok(Dossier::default()),
        }
    }

    /// Stores the profile in place of the last one.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written. The last one is then still there.
    pub async fn save_dossier(&self, dossier: &Dossier) -> Result<(), StoreError> {
        write_dossier(&self.writer, dossier).await
    }
}

pub(crate) async fn write_dossier(
    database: impl SqliteExecutor<'_>,
    dossier: &Dossier,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO dossier (id, value) VALUES (1, ?1) \
         ON CONFLICT (id) DO UPDATE SET value = excluded.value",
    )
    .bind(serde_json::to_string(dossier)?)
    .execute(database)
    .await?;
    Ok(())
}
