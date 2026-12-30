//! All data at once: a backup in one file, the way back from it, and an empty start.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::Path;

use lg_store::{StoreError, Whole};
use serde::Serialize;
use tempfile::TempDir;
use thiserror::Error;

use crate::cv::spawn;
use crate::session::Session;
use crate::{App, AppError};

/// The largest backup. The copies of sent files are the most of it, and this is room for thousands of applications.
const LARGEST: u64 = 1024 * 1024 * 1024;
/// The start of the name of the folder where the app keeps a chosen backup until the person says yes.
const CHOSEN: &str = "restore-";

/// Why a backup cannot be written or used. The data of the person is then as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupProblem {
    /// The file is no backup of the app, or not a whole one.
    #[error("the file is no whole backup")]
    Damaged,
    /// A newer version of the app wrote it.
    #[error("a newer version wrote the backup")]
    Newer,
    /// The file is larger than any backup.
    #[error("the file is too large")]
    TooLarge,
    /// The file cannot be read.
    #[error("the file cannot be read")]
    Unreadable,
    /// The folder of the data is no place for a backup.
    #[error("the backup would be in the folder of the data")]
    Inside,
    /// No backup waits for a yes.
    #[error("no backup is chosen")]
    NotChosen,
}

/// What a backup has, so the person knows which one it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BackupView {
    /// The name of the person. It is empty when the profile has none.
    pub name: String,
    /// How many jobs it has.
    pub jobs: usize,
}

/// Something that is still there after everything else was deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Left {
    /// Old text can still be in the files of the database until the app closes.
    Traces,
    /// Files of the documents.
    Documents,
    /// The key of a model, in the storage of the system.
    Key,
    /// The folder of the extension, or what a browser knows about the app.
    Extension,
}

/// A backup that waits for a yes, in a folder of its own that goes away with it.
#[derive(Debug)]
pub(crate) struct ChosenBackup {
    whole: Whole,
    _folder: TempDir,
}

impl App {
    /// The name that a new backup gets.
    #[must_use]
    pub fn backup_name(&self) -> String {
        format!("Labor Grimoire {}.{}", self.now().date(), Self::BACKUP)
    }

    /// The end of the name of a backup.
    pub const BACKUP: &str = "sqlite";

    /// Writes everything into one file, but no key and no file that the app can make again. An older file with this name
    /// stays until the new one is whole.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written, or if it would be in the folder of the data.
    pub async fn save_backup(&self, path: &Path) -> Result<(), AppError> {
        let folder = path
            .parent()
            .ok_or_else(|| AppError::Save(io::ErrorKind::InvalidFilename.into()))?
            .to_owned();
        let data = self.documents.data();
        let file = spawn(move || {
            let real = folder.canonicalize().map_err(AppError::Save)?;
            let is_inside = data
                .and_then(|data| data.canonicalize().ok())
                .is_some_and(|data| real.starts_with(data));
            if is_inside {
                return Err(BackupProblem::Inside.into());
            }
            tempfile::NamedTempFile::new_in(real)
                .map(tempfile::NamedTempFile::into_temp_path)
                .map_err(AppError::Save)
        })
        .await?;
        self.store.save_whole(&file).await?;
        let path = path.to_owned();
        spawn(move || {
            File::options()
                .write(true)
                .open(&file)
                .and_then(|file| file.sync_all())
                .and_then(|()| file.persist(path).map_err(io::Error::from))
                .map_err(AppError::Save)
        })
        .await
    }

    /// Reads a backup and keeps it until [`App::restore`] or [`App::leave_backup`]. The file of the person stays closed
    /// after this, and nothing changes yet.
    ///
    /// # Errors
    ///
    /// Fails if the file is no whole backup of this version or an older one.
    pub async fn choose_backup(&self, path: &Path) -> Result<BackupView, AppError> {
        let mut chosen = self.chosen_backup.lock().await;
        *chosen = None;
        let place = self.documents.data().unwrap_or_else(std::env::temp_dir);
        let path = path.to_owned();
        let (folder, copy) = spawn(move || {
            let folder = tempfile::Builder::new()
                .prefix(CHOSEN)
                .tempdir_in(place)
                .map_err(AppError::Save)?;
            let copy = folder.path().join("backup.sqlite");
            copy_whole(&path, &copy)?;
            Ok::<_, AppError>((folder, copy))
        })
        .await?;
        let whole = Whole::read(&copy).await.map_err(|error| match error {
            StoreError::Newer => BackupProblem::Newer.into(),
            StoreError::Damaged(_) => BackupProblem::Damaged.into(),
            error => AppError::Store(error),
        })?;
        let view = BackupView {
            name: whole.name.clone(),
            jobs: whole.jobs,
        };
        *chosen = Some(ChosenBackup {
            whole,
            _folder: folder,
        });
        Ok(view)
    }

    /// Forgets the chosen backup.
    pub async fn leave_backup(&self) {
        *self.chosen_backup.lock().await = None;
    }

    /// Puts the chosen backup in the place of everything. The model server and its key stay, because they belong to this
    /// computer. It goes on to its end also when nobody waits for it.
    ///
    /// # Errors
    ///
    /// Fails if no backup is chosen or the database cannot be written. Everything is then as before.
    pub async fn restore(&self) -> Result<(), AppError> {
        let app = self.clone();
        to_the_end(async move {
            let chosen = app.chosen_backup.lock().await.take();
            let chosen = chosen.ok_or(BackupProblem::NotChosen)?;
            let _folder = app.folder.lock().await;
            let mut session = app.session.lock().await;
            app.store.replace_all(&chosen.whole).await?;
            let settings = app.store.settings().await?;
            let dossier = app.store.dossier().await?;
            let library = app.store.library().await?;
            app.start_again(
                &mut session,
                Session::new(dossier, library, settings.interval),
                settings.help,
            );
            // A file of a job from before can stay only when the system holds it, and the next start removes it.
            if let Err(error) = app.documents.clear().await {
                eprintln!("Old documents stay: {error}");
            }
            Ok(())
        })
        .await
    }

    /// Deletes the data, the documents, the key and what the browsers know, and says what is still there. It tries each
    /// part, also when another one fails, and goes on to its end also when nobody waits for it.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written. Everything is then as before.
    pub async fn delete_everything(&self) -> Result<Vec<Left>, AppError> {
        let app = self.clone();
        to_the_end(async move {
            *app.chosen_backup.lock().await = None;
            let (is_key_left, mut left) = app.leaving_server(app.delete_data()).await?;
            if is_key_left {
                left.push(Left::Key);
            }
            Ok(left)
        })
        .await
    }

    /// Deletes everything but the key. The jobs that wait in the folder of the browser go away in the same turn, so none
    /// of them is taken later.
    async fn delete_data(&self) -> Result<Vec<Left>, AppError> {
        let _folder = self.folder.lock().await;
        let mut session = self.session.lock().await;
        let mut left = Vec::new();
        if !self.store.clear().await? {
            left.push(Left::Traces);
        }
        self.start_again(&mut session, Session::default(), false);
        if self.documents.clear().await.is_err() {
            left.push(Left::Documents);
        }
        if let Some(connector) = self.connector.clone()
            && spawn(move || connector.remove().map_err(AppError::Save))
                .await
                .is_err()
        {
            left.push(Left::Extension);
        }
        Ok(left)
    }

    /// Goes on with other data. It has no step to undo, no request to a model and no old search.
    fn start_again(&self, session: &mut Session, mut next: Session, is_help_on: bool) {
        session.helps.stop_all();
        next.helps.turn(is_help_on);
        next.era = session.era + 1;
        *session = next;
        self.answers.clear();
        self.wake.notify_one();
    }
}

/// Runs a work that nobody can stop in the middle.
async fn to_the_end<T: Send + 'static>(
    work: impl Future<Output = Result<T, AppError>> + Send + 'static,
) -> Result<T, AppError> {
    tokio::spawn(work)
        .await
        .map_err(|error| AppError::Save(io::Error::other(error)))?
}

/// Copies a file of the person, but never more than a backup can have.
fn copy_whole(from: &Path, to: &Path) -> Result<(), AppError> {
    let unreadable = |_| BackupProblem::Unreadable;
    // Opening something that is no file, such as a pipe, could wait for ever.
    let about = fs::metadata(from).map_err(unreadable)?;
    if !about.is_file() {
        return Err(BackupProblem::Unreadable.into());
    }
    if about.len() > LARGEST {
        return Err(BackupProblem::TooLarge.into());
    }
    // The file can still grow.
    let mut source = File::open(from).map_err(unreadable)?.take(LARGEST + 1);
    let mut copy = File::create_new(to).map_err(AppError::Save)?;
    if io::copy(&mut source, &mut copy).map_err(AppError::Save)? > LARGEST {
        return Err(BackupProblem::TooLarge.into());
    }
    Ok(())
}

/// Removes backups that an end in the middle of the work left in the folder of the data.
pub(crate) fn forget_chosen(data: &Path) -> io::Result<()> {
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        let is_ours = entry.file_name().to_string_lossy().starts_with(CHOSEN);
        if is_ours && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
