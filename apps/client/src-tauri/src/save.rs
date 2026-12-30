//! Files where the person says. The dialog of the system opens from here, so the page never knows a path.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lg_app::{App, AppError, BackupView, CvFile, SavedCv, TableFile};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;

use crate::commands::CommandError;
use crate::window;

/// The folder of the last file, so that several applications go to the same place. It is forgotten with the app.
#[derive(Debug, Default)]
pub struct LastFolder(Mutex<Option<PathBuf>>);

impl LastFolder {
    fn get(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn set(&self, folder: &Path) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(folder.to_owned());
    }
}

/// Asks for a place and writes the file there. Returns nothing when the person closes the dialog without one.
///
/// # Errors
///
/// Fails if the window is gone, or if the file cannot be written there.
pub async fn save(
    app: &AppHandle,
    file: CvFile,
    title: &str,
) -> Result<Option<SavedCv>, CommandError> {
    let (revision, name) = (file.revision.clone(), file.name.clone());
    let (difference, end) = (file.difference.clone(), file.kind.extension());
    let saved = place(app, &name, end, title, move |path| file.save(path)).await?;
    Ok(saved.map(|name| SavedCv {
        revision,
        name,
        difference,
    }))
}

/// Saves the table of the jobs, as [`save`] does, and returns the name of the file.
///
/// # Errors
///
/// Fails as [`save`].
pub async fn save_table(
    app: &AppHandle,
    file: TableFile,
    title: &str,
) -> Result<Option<String>, CommandError> {
    let name = file.name.clone();
    place(app, &name, TableFile::EXTENSION, title, move |path| {
        file.save(path)
    })
    .await
}

/// Saves everything in one file, and returns its name. The app remembers no folder of a backup, because the documents of
/// an application go somewhere else.
///
/// # Errors
///
/// Fails as [`save`], or if the folder is the one of the data.
pub async fn save_backup(
    handle: &AppHandle,
    app: &App,
    title: &str,
) -> Result<Option<String>, CommandError> {
    let name = app.backup_name();
    let Some(path) = ask(handle, &name, App::BACKUP, title).await? else {
        return Ok(None);
    };
    app.save_backup(&path).await?;
    Ok(Some(file_name(&path).unwrap_or(name)))
}

/// Asks for a backup and reads what it has. Returns nothing when the person closes the dialog without one.
///
/// # Errors
///
/// Fails if the window is gone, or if the file is no backup that this version can read.
pub async fn choose_backup(
    handle: &AppHandle,
    app: &App,
    title: &str,
) -> Result<Option<BackupView>, CommandError> {
    let dialog = dialog(handle, App::BACKUP, title)?;
    let (answer, chosen) = oneshot::channel();
    dialog.pick_file(move |path| {
        // Nobody waits any more only when the app closes.
        let _ = answer.send(path);
    });
    let Some(path) = path_of(chosen).await? else {
        return Ok(None);
    };
    Ok(Some(app.choose_backup(&path).await?))
}

/// Asks for a place and lets `write` put a file there. Returns the name of the file.
async fn place(
    app: &AppHandle,
    name: &str,
    end: &str,
    title: &str,
    write: impl FnOnce(&Path) -> Result<PathBuf, AppError> + Send + 'static,
) -> Result<Option<String>, CommandError> {
    let Some(path) = ask(app, name, end, title).await? else {
        return Ok(None);
    };
    let saved = tauri::async_runtime::spawn_blocking(move || write(&path)).await??;
    if let Some(folder) = saved.parent() {
        app.state::<LastFolder>().set(folder);
    }
    Ok(Some(file_name(&saved).unwrap_or_else(|| name.to_owned())))
}

fn file_name(path: &Path) -> Option<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

async fn ask(
    app: &AppHandle,
    name: &str,
    end: &str,
    title: &str,
) -> Result<Option<PathBuf>, CommandError> {
    let dialog = dialog(app, end, title)?.set_file_name(name);
    let (answer, chosen) = oneshot::channel();
    dialog.save_file(move |path| {
        // Nobody waits any more only when the app closes.
        let _ = answer.send(path);
    });
    path_of(chosen).await
}

/// A dialog for files with this end, in the folder of the last file.
fn dialog(app: &AppHandle, end: &str, title: &str) -> Result<FileDialogBuilder<Wry>, CommandError> {
    let mut dialog = app
        .dialog()
        .file()
        .set_parent(&window::main(app)?)
        .set_title(title)
        .add_filter(end.to_uppercase(), &[end]);
    // A system without a folder for documents starts where it wants.
    let folder = app.state::<LastFolder>().get();
    if let Some(folder) = folder.or_else(|| app.path().document_dir().ok()) {
        dialog = dialog.set_directory(folder);
    }
    Ok(dialog)
}

async fn path_of(
    chosen: oneshot::Receiver<Option<FilePath>>,
) -> Result<Option<PathBuf>, CommandError> {
    // Without an answer the dialog never opened, because the window is closing.
    let Some(path) = chosen.await.map_err(|_| tauri::Error::WindowNotFound)? else {
        return Ok(None);
    };
    path.into_path()
        .map(Some)
        .map_err(|error| CommandError::Window(error.to_string()))
}
