//! The database of Labor Grimoire. It is one SQLite file on the device of the user.

mod settings;

use std::path::Path;

use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use thiserror::Error;

pub use settings::{Setting, Settings, Theme, WindowSize};

/// Every change of the shape of the database, in order. A published file never changes.
static MIGRATIONS: Migrator = sqlx::migrate!();

/// SQLite has one writer. The other connections let the interface read while something is written.
const CONNECTIONS: u32 = 4;

/// Why the data of the user cannot be read or written.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The database refused a request.
    #[error("the database cannot be used: {0}")]
    Database(#[from] sqlx::Error),
    /// The database is damaged, or a newer version of the app wrote it.
    #[error("the database has a shape that this version does not know: {0}")]
    Shape(#[from] MigrateError),
}

/// The open database.
#[derive(Clone, Debug)]
pub struct Store {
    pool: SqlitePool,
}

impl Store {
    /// Opens the database, and creates or updates it when needed.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be opened, is damaged, or belongs to a newer version of the app.
    pub async fn open(path: &Path) -> Result<Self, StoreError> {
        let options = options()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(CONNECTIONS)
            .connect_with(options)
            .await?;
        Self::with(pool).await
    }

    /// Opens a database in memory, which ends with the app.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory.
    pub async fn temporary() -> Result<Self, StoreError> {
        // Each connection would have its own database, so there is only one, and it never closes.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options().in_memory(true))
            .await?;
        Self::with(pool).await
    }

    async fn with(pool: SqlitePool) -> Result<Self, StoreError> {
        MIGRATIONS.run(&pool).await?;
        Ok(Self { pool })
    }

    /// Finishes all writes and closes the file.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

fn options() -> SqliteConnectOptions {
    // Text that the person deletes is overwritten in the file, and not only marked as free.
    SqliteConnectOptions::new()
        .foreign_keys(true)
        .pragma("secure_delete", "ON")
}
