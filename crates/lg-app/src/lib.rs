//! The only door to the product. The commands of the desktop app, the browser extension and the tests call the
//! same functions here.

mod folder;

use std::io;
use std::path::{Path, PathBuf};

pub use lg_core::language::Language;
use lg_store::Store;
pub use lg_store::{Setting, Settings, StoreError, Theme, WindowSize};
use thiserror::Error;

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
}

/// The open app: one folder with the data of one person.
#[derive(Clone, Debug)]
pub struct App {
    store: Store,
    kept: bool,
}

impl App {
    /// Opens the data in a folder. It creates what is missing, and only this user of the system can read it.
    ///
    /// # Errors
    ///
    /// Fails if the folder or the database cannot be used.
    pub async fn open(folder: &Path) -> Result<Self, AppError> {
        folder::create_private(folder)
            .map_err(|error| AppError::Folder(folder.to_owned(), error))?;
        Ok(Self {
            store: Store::open(&folder.join(DATABASE)).await?,
            kept: true,
        })
    }

    /// Opens an app that forgets everything at its end.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory.
    pub async fn temporary() -> Result<Self, AppError> {
        Ok(Self {
            store: Store::temporary().await?,
            kept: false,
        })
    }

    /// Tells whether the data still exists after the app closes.
    #[must_use]
    pub fn is_kept(&self) -> bool {
        self.kept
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
