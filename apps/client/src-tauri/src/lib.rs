//! Thin Tauri layer over the crates of Labor Grimoire.

mod commands;
mod extension;
mod save;
mod window;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lg_app::{App, AppError, NotKept, Opener, Settings, SystemVault};
use lg_sources::net::Net;
use lg_sources::net::model::ModelNet;
use tauri::{AppHandle, Manager};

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
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            let Some((data, settings)) = tauri::async_runtime::block_on(open(&folder))? else {
                app.handle().exit(0);
                return Ok(());
            };
            let is_kept = data.not_kept().is_none();
            let mut data = data.opening_with(Opener::of_this_system());
            match Net::new() {
                Ok(net) => data = data.asking(Arc::new(net)),
                // Everything else works without it, and a link then says that no site answers.
                Err(error) => eprintln!("No site can be asked: {error}"),
            }
            match ModelNet::new() {
                Ok(net) => data = data.asking_models(Arc::new(net)),
                // Copy and paste works without it.
                Err(error) => eprintln!("No model can be asked: {error}"),
            }
            if is_kept {
                data = data.storing_keys_in(Arc::new(SystemVault::new(&app.config().identifier)));
                match extension::connector(app.handle(), &folder) {
                    Ok(connector) => {
                        data = data.connecting_with(connector);
                        tauri::async_runtime::spawn(extension::refresh(data.clone()));
                    }
                    Err(error) => eprintln!("No browser can be connected: {error}"),
                }
            }
            let (worker, watcher, host) = (data.clone(), data.clone(), data.clone());
            tauri::async_runtime::spawn(async move {
                worker
                    .work(|error| eprintln!("The work in the background: {error}"))
                    .await;
            });
            tauri::async_runtime::spawn(async move {
                watcher
                    .watch(|error| eprintln!("The companies in the background: {error}"))
                    .await;
            });
            app.manage(data);
            app.manage(save::LastFolder::default());
            window::create(app.handle(), settings.theme, settings.window)?;
            if is_kept {
                tauri::async_runtime::spawn(answer(app.handle().clone(), host, folder));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::preferences,
            commands::save_setting,
            commands::profile,
            commands::change,
            commands::receive,
            commands::jobs,
            commands::job,
            commands::add_job,
            commands::read_link,
            commands::add_found,
            commands::find,
            commands::search_companies,
            commands::local_companies,
            commands::follow,
            commands::unfollow,
            commands::check_company,
            commands::read_opening,
            commands::search_remote,
            commands::open_page,
            commands::change_job,
            commands::answer,
            commands::cv,
            commands::cv_text,
            commands::save_cv,
            commands::happen,
            commands::remind,
            commands::progress,
            commands::files,
            commands::show_files,
            commands::open_address,
            commands::extension,
            commands::connect_browsers,
            commands::show_extension,
            commands::sheet,
            commands::reply,
            commands::choose_country,
            commands::today,
            commands::library,
            commands::change_library,
            commands::sent,
            commands::journal,
            commands::change_journal,
            commands::letter,
            commands::change_letter,
            commands::ask_help,
            commands::read_help,
            commands::look_help,
            commands::use_help,
            commands::affirm_help,
            commands::end_help,
            commands::server,
            commands::connect_server,
            commands::server_models,
            commands::choose_model,
            commands::disconnect_server,
            commands::about,
            commands::save_backup,
            commands::choose_backup,
            commands::leave_backup,
            commands::restore,
            commands::delete_everything,
            commands::send_help,
            commands::stop_help,
            commands::save_letter,
            commands::save_table,
            commands::remove_job,
            commands::undo,
            commands::redo,
            commands::show_window,
            commands::closing,
            commands::stay_open,
            commands::close_window,
        ])
        .run(context)
}

/// Opens the data of the user. Without it the app still starts, and the interface says why nothing is kept. If the app
/// is already open, this start shows the window of the other one and returns nothing.
async fn open(folder: &Path) -> Result<Option<(App, Settings)>, AppError> {
    match read(folder).await {
        Ok(found) => Ok(Some(found)),
        Err(error @ AppError::AlreadyOpen) => {
            eprintln!("{error}");
            if let Err(error) = lg_app::knock(folder).await {
                eprintln!("The open app does not answer: {error}");
            }
            Ok(None)
        }
        Err(error) => {
            eprintln!("{error}");
            let reason = NotKept::from(&error);
            let data = App::temporary(Some(reason)).await?;
            Ok(Some((data, Settings::default())))
        }
    }
}

/// Answers a second start and the extension of the browser. Without a door, only these two do not work.
async fn answer(app: AppHandle, data: App, folder: PathBuf) {
    let show = move || {
        if let Err(error) = window::raise(&app) {
            eprintln!("The window cannot be shown: {error}");
        }
    };
    let report = |error: &dyn Error| eprintln!("A visitor of the app: {error}");
    if let Err(error) = data.open_door(&folder, show, report).await {
        eprintln!("Neither a second start nor the browser can reach this app: {error}");
    }
}

async fn read(folder: &Path) -> Result<(App, Settings), AppError> {
    let data = App::open(folder).await?;
    let settings = data.settings().await?;
    Ok((data, settings))
}
