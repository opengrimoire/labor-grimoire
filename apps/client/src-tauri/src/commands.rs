//! Commands that the interface can call. Each one only reads its input and calls a crate.

use lg_app::{
    App, AppError, Change, Failure, FileBytes, Preferences, ProfileView, Received, Setting,
};
use serde::Serialize;
use tauri::{AppHandle, State};
use thiserror::Error;

use crate::window;

/// Why a command failed. The interface has a text for each kind.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CommandError {
    /// The window did not follow a request.
    #[error("the window cannot be changed: {0}")]
    Window(String),
    /// The app did not do it.
    #[error(transparent)]
    #[serde(untagged)]
    App(Failure),
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        Self::App(error.into())
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        Self::Window(error.to_string())
    }
}

/// Reads the choices of the user.
#[tauri::command]
pub async fn preferences(app: State<'_, App>) -> Result<Preferences, CommandError> {
    Ok(app.preferences().await?)
}

/// Stores one choice, and gives the title bar its theme.
#[tauri::command]
pub async fn save_setting(
    handle: AppHandle,
    app: State<'_, App>,
    setting: Setting,
) -> Result<(), CommandError> {
    if let Setting::Theme(theme) = setting {
        window::set_theme(&handle, theme)?;
    }
    Ok(app.save_setting(setting).await?)
}

/// Reads the profile.
#[tauri::command]
pub async fn profile(app: State<'_, App>) -> Result<ProfileView, CommandError> {
    Ok(app.profile().await)
}

/// Changes the profile. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change(
    app: State<'_, App>,
    changes: Vec<Change>,
    writing: Option<String>,
) -> Result<ProfileView, CommandError> {
    Ok(app.change(&changes, writing.as_deref()).await?)
}

/// Brings the facts of a file or of a pasted text into the profile.
#[tauri::command]
pub async fn receive(
    app: State<'_, App>,
    name: String,
    data: FileBytes,
) -> Result<Received, CommandError> {
    Ok(app.receive(&name, data.as_ref()).await?)
}

/// Goes back one step.
#[tauri::command]
pub async fn undo(app: State<'_, App>) -> Result<ProfileView, CommandError> {
    Ok(app.undo().await?)
}

/// Repeats the last step that was undone.
#[tauri::command]
pub async fn redo(app: State<'_, App>) -> Result<ProfileView, CommandError> {
    Ok(app.redo().await?)
}

/// Shows the window when the first colors and texts are right.
#[tauri::command]
pub fn show_window(handle: AppHandle) -> Result<(), CommandError> {
    Ok(window::show(&handle)?)
}

/// Answers when the person closes the window. The interface then calls [`stay_open`] or [`close_window`].
#[tauri::command]
pub async fn closing(handle: AppHandle) {
    window::closing(&handle).await;
}

/// Keeps the window open. The interface stores what waits, and asks the person about what it cannot store.
#[tauri::command]
pub fn stay_open(handle: AppHandle) {
    window::stay_open(&handle);
}

/// Closes the window. Everything is stored, or the person accepts that it is not.
#[tauri::command]
pub fn close_window(handle: AppHandle) -> Result<(), CommandError> {
    Ok(window::close(&handle)?)
}
