//! Saving a file where the person says. The dialog of the system opens from here, so the page never knows a path.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lg_app::{CvFile, SavedCv};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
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
    let Some(path) = ask(app, &file, title).await? else {
        return Ok(None);
    };
    let (revision, name) = (file.revision.clone(), file.name.clone());
    let difference = file.difference.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || file.save(&path)).await??;
    if let Some(folder) = saved.parent() {
        app.state::<LastFolder>().set(folder);
    }
    Ok(Some(SavedCv {
        revision,
        name: saved
            .file_name()
            .map_or(name, |name| name.to_string_lossy().into_owned()),
        difference,
    }))
}

async fn ask(app: &AppHandle, file: &CvFile, title: &str) -> Result<Option<PathBuf>, CommandError> {
    let end = file.kind.extension();
    let mut dialog = app
        .dialog()
        .file()
        .set_parent(&window::main(app)?)
        .set_title(title)
        .set_file_name(&file.name)
        .add_filter(end.to_uppercase(), &[end]);
    // A system without a folder for documents starts where it wants.
    let folder = app.state::<LastFolder>().get();
    if let Some(folder) = folder.or_else(|| app.path().document_dir().ok()) {
        dialog = dialog.set_directory(folder);
    }
    let (answer, chosen) = oneshot::channel();
    dialog.save_file(move |path| {
        // Nobody waits any more only when the app closes.
        let _ = answer.send(path);
    });
    // Without an answer the dialog never opened, because the window is closing.
    let Some(path) = chosen.await.map_err(|_| tauri::Error::WindowNotFound)? else {
        return Ok(None);
    };
    path.into_path()
        .map(Some)
        .map_err(|error| CommandError::Window(error.to_string()))
}
