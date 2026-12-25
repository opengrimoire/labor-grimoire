//! Why the data of the user cannot be read or written.

use sqlx::migrate::MigrateError;
use thiserror::Error;

/// The part of an SQLite error code that names the problem. The rest has details.
const PRIMARY: i32 = 0xff;
/// `SQLITE_CORRUPT`: the content of the file makes no sense.
const CORRUPT: i32 = 11;
/// `SQLITE_FULL`: the disk has no space.
const FULL: i32 = 13;
/// `SQLITE_NOTADB`: the file is something else.
const NOT_A_DATABASE: i32 = 26;

/// Why the data of the user cannot be read or written.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A newer version of the app wrote the database.
    #[error("a newer version of the app wrote the database")]
    Newer,
    /// The content of the database cannot be understood.
    #[error("the database is damaged: {0}")]
    Damaged(String),
    /// The disk has no space.
    #[error("the disk is full")]
    Full,
    /// The database refused a request for another reason.
    #[error("the database cannot be used: {0}")]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        let code = error
            .as_database_error()
            .and_then(|error| error.code()?.parse::<i32>().ok())
            .map(|code| code & PRIMARY);
        match code {
            Some(CORRUPT | NOT_A_DATABASE) => Self::Damaged(error.to_string()),
            Some(FULL) => Self::Full,
            _ => Self::Database(error),
        }
    }
}

impl From<MigrateError> for StoreError {
    fn from(error: MigrateError) -> Self {
        match error {
            MigrateError::Execute(error) | MigrateError::ExecuteMigration(error, _) => error.into(),
            // This version does not have a migration that already ran, or has another one with its number.
            MigrateError::VersionMissing(_) | MigrateError::VersionMismatch(_) => Self::Newer,
            other => Self::Damaged(other.to_string()),
        }
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Damaged(error.to_string())
    }
}

impl From<jiff::Error> for StoreError {
    fn from(error: jiff::Error) -> Self {
        Self::Damaged(error.to_string())
    }
}
