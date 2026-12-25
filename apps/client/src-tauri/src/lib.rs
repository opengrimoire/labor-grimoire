//! Thin Tauri layer over the crates of Labor Grimoire.

mod commands;
mod window;

use std::path::Path;

use lg_app::{App, AppError, NotKept, Settings};
use tauri::Manager;

/// A development build adds this to its identifier, so it never touches the data of the installed app.
const DEVELOPMENT: &str = ".dev";

/// Starts the app and blocks until its window closes.
///
/// # Errors
///
/// Returns the Tauri error when the app cannot start.
pub fn run() -> tauri::Result<()> {
    let mut context = tauri::generate_context!();
    if cfg!(debug_assertions) {
        context.config_mut().identifier.push_str(DEVELOPMENT);
    }
    tauri::Builder::default()
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            let (data, settings) = tauri::async_runtime::block_on(open(&folder))?;
            app.manage(data);
            window::create(app.handle(), settings.theme, settings.window)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::preferences,
            commands::save_setting,
            commands::show_window,
        ])
        .run(context)
}

/// Opens the data of the user. Without it the app still starts, and the interface says why nothing is kept.
async fn open(folder: &Path) -> Result<(App, Settings), AppError> {
    match read(folder).await {
        Ok(found) => Ok(found),
        Err(error) => {
            eprintln!("{error}");
            let reason = NotKept::from(&error);
            Ok((App::temporary(Some(reason)).await?, Settings::default()))
        }
    }
}

async fn read(folder: &Path) -> Result<(App, Settings), AppError> {
    let data = App::open(folder).await?;
    let settings = data.settings().await?;
    Ok((data, settings))
}
