//! Entry point of the desktop app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // The app starts itself again to read a file, and that process never opens the data or a window.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == lg_app::READ_FILE)
    {
        return lg_app::read_file();
    }
    match labor_grimoire_lib::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Labor Grimoire could not start: {error}");
            ExitCode::FAILURE
        }
    }
}
