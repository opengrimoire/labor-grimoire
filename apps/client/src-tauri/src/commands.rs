//! Commands that the interface can call. Each one only reads its input and calls a crate.

use lg_app::{
    AddedJob, App, AppError, Change, CvText, CvView, Failure, FileBytes, FileKind, Happened, Id,
    JobChange, JobView, JobsView, Moved, NewAnswer, Preferences, ProfileView, Progress, Received,
    Rows, SavedCv, Setting,
};
use serde::Serialize;
use tauri::{AppHandle, State};
use thiserror::Error;

use crate::{save, window};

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

/// Reads the list of the jobs.
#[tauri::command]
pub async fn jobs(app: State<'_, App>) -> Result<JobsView, CommandError> {
    Ok(app.jobs().await?)
}

/// Reads one job.
#[tauri::command]
pub async fn job(app: State<'_, App>, id: String) -> Result<JobView, CommandError> {
    Ok(app.job(&id).await?)
}

/// Saves the text of a posting as a job.
#[tauri::command]
pub async fn add_job(app: State<'_, App>, text: String) -> Result<AddedJob, CommandError> {
    Ok(app.add_job(&text).await?)
}

/// Corrects a job. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change_job(
    app: State<'_, App>,
    id: String,
    changes: Vec<JobChange>,
    writing: Option<String>,
) -> Result<JobView, CommandError> {
    Ok(app.change_job(&id, &changes, writing.as_deref()).await?)
}

/// Writes a new fact as the answer to a requirement of a job.
#[tauri::command]
pub async fn answer(
    app: State<'_, App>,
    id: String,
    answer: NewAnswer,
) -> Result<Moved, CommandError> {
    Ok(app.answer(&id, answer).await?)
}

/// Makes the CV of a job for the screen.
#[tauri::command]
pub async fn cv(app: State<'_, App>, id: String) -> Result<CvView, CommandError> {
    Ok(app.cv_view(&id).await?)
}

/// Reads the CV of a job as a machine does.
#[tauri::command]
pub async fn cv_text(
    app: State<'_, App>,
    id: String,
    kind: FileKind,
) -> Result<CvText, CommandError> {
    Ok(app.cv_text(&id, kind).await?)
}

/// Saves the CV of a job where the person says. `title` is the one of the dialog. Without a place there is no file.
#[tauri::command]
pub async fn save_cv(
    handle: AppHandle,
    app: State<'_, App>,
    id: String,
    kind: FileKind,
    title: String,
) -> Result<Option<SavedCv>, CommandError> {
    let file = app.cv_file(&id, kind).await?;
    save::save(&handle, file, &title).await
}

/// Moves the applications to some jobs.
#[tauri::command]
pub async fn happen(
    app: State<'_, App>,
    ids: Vec<Id>,
    happened: Happened,
) -> Result<Rows, CommandError> {
    Ok(app.happen(&ids, happened).await?)
}

/// Waits until the work in the background finished more applications than the interface knows.
#[tauri::command]
pub async fn progress(app: State<'_, App>, since: usize) -> Result<Progress, CommandError> {
    Ok(app.progress(since).await?)
}

/// Deletes a job.
#[tauri::command]
pub async fn remove_job(app: State<'_, App>, id: String) -> Result<JobsView, CommandError> {
    Ok(app.remove_job(&id).await?)
}

/// Goes back one step.
#[tauri::command]
pub async fn undo(app: State<'_, App>) -> Result<Moved, CommandError> {
    Ok(app.undo().await?)
}

/// Repeats the last step that was undone.
#[tauri::command]
pub async fn redo(app: State<'_, App>) -> Result<Moved, CommandError> {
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
