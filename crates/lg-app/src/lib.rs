//! The only door to the product. The commands of the desktop app, the browser extension and the tests call the
//! same functions here.

mod folder;
mod profile;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use lg_core::change::{Change, ChangeError};
pub use lg_core::language::Language;
use lg_store::Store;
pub use lg_store::{Setting, Settings, StoreError, Theme, WindowSize};
pub use profile::ProfileView;
use serde::Serialize;
use thiserror::Error;
use tokio::sync::Mutex;

use crate::profile::Session;

/// Name of the database in the folder of the app.
const DATABASE: &str = "labor.sqlite";

/// Why the app could not do something.
#[derive(Debug, Error)]
pub enum AppError {
    /// The folder of the data cannot be created or closed to other users.
    #[error("the folder {0} cannot be used: {1}")]
    Folder(PathBuf, io::Error),
    /// The data cannot be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The profile cannot change in this way.
    #[error(transparent)]
    Change(#[from] ChangeError),
}

/// Why nothing of this session is kept. The interface has a text for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotKept {
    /// A newer version of the app wrote the data.
    Newer,
    /// The data cannot be understood.
    Damaged,
    /// The disk has no space.
    Full,
    /// The folder or the file cannot be used.
    Folder,
}

impl From<&AppError> for NotKept {
    fn from(error: &AppError) -> Self {
        match error {
            AppError::Store(StoreError::Newer) => Self::Newer,
            AppError::Store(StoreError::Damaged(_)) => Self::Damaged,
            AppError::Store(StoreError::Full) => Self::Full,
            AppError::Store(StoreError::Database(_))
            | AppError::Folder(..)
            | AppError::Change(_) => Self::Folder,
        }
    }
}

/// The open app: one folder with the data of one person.
#[derive(Clone, Debug)]
pub struct App {
    store: Store,
    session: Arc<Mutex<Session>>,
    not_kept: Option<NotKept>,
}

impl App {
    /// Opens the data in a folder. It creates what is missing, and only this user of the system can read it.
    ///
    /// # Errors
    ///
    /// Fails if the folder or the database cannot be used. The data then stays as it was.
    pub async fn open(folder: &Path) -> Result<Self, AppError> {
        folder::create_private(folder)
            .map_err(|error| AppError::Folder(folder.to_owned(), error))?;
        Self::with(Store::open(&folder.join(DATABASE)).await?, None).await
    }

    /// Opens an app that forgets everything at its end, and says why.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory.
    pub async fn temporary(reason: Option<NotKept>) -> Result<Self, AppError> {
        Self::with(Store::temporary().await?, reason).await
    }

    async fn with(store: Store, not_kept: Option<NotKept>) -> Result<Self, AppError> {
        let session = Session::new(store.dossier().await?);
        Ok(Self {
            store,
            session: Arc::new(Mutex::new(session)),
            not_kept,
        })
    }

    /// Why the data is gone after the app closes, or nothing when it is kept.
    #[must_use]
    pub fn not_kept(&self) -> Option<NotKept> {
        self.not_kept
    }

    /// Reads the choices of the user.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn settings(&self) -> Result<Settings, AppError> {
        Ok(self.store.settings().await?)
    }

    /// Stores one choice of the user.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_setting(&self, setting: Setting) -> Result<(), AppError> {
        Ok(self.store.save_setting(setting).await?)
    }
}
