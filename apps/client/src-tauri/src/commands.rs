//! Commands that the interface can call. Each one only reads its input and calls a crate.

use lg_app::{App, AppError, Language, NotKept, Setting, Theme};
use serde::Serialize;
use tauri::{AppHandle, State};
use thiserror::Error;

use crate::window;

/// Why a command failed. The interface has a text for each kind.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CommandError {
    /// The data of the user cannot be read or written.
    #[error("the data cannot be read or stored: {0}")]
    Data(String),
    /// The window did not follow a request.
    #[error("the window cannot be changed: {0}")]
    Window(String),
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        Self::Data(error.to_string())
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        Self::Window(error.to_string())
    }
}

/// The choices that the interface shows.
#[derive(Debug, Serialize)]
pub struct Preferences {
    theme: Theme,
    language: Option<Language>,
    not_kept: Option<NotKept>,
}

/// Reads the choices of the user.
#[tauri::command]
pub async fn preferences(app: State<'_, App>) -> Result<Preferences, CommandError> {
    let settings = app.settings().await?;
    Ok(Preferences {
        theme: settings.theme,
        language: settings.language,
        not_kept: app.not_kept(),
    })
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

/// Shows the window when the first colors and texts are right.
#[tauri::command]
pub fn show_window(handle: AppHandle) -> Result<(), CommandError> {
    Ok(window::show(&handle)?)
}
