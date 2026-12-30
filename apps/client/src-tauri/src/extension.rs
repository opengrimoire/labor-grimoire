//! The extension that the app carries, and the computer where it connects the browsers.

use std::error::Error;
use std::path::Path;

use lg_app::{App, Computer, Connector};
use tauri::{AppHandle, Manager};

/// The files of the extension, as its build made them.
const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/extension.rs"));

/// Prepares the way to the browsers of this computer.
pub fn connector(app: &AppHandle, data: &Path) -> Result<Connector, Box<dyn Error>> {
    let path = app.path();
    let settings = if cfg!(windows) {
        path.local_data_dir()
    } else {
        path.config_dir()
    };
    let computer = Computer::new(settings?, path.home_dir()?);
    let program = Connector::program_of_this_app()?;
    Ok(Connector::new(FILES, program, data.to_owned(), computer))
}

/// Brings the extension that the person has to the version of this app.
pub async fn refresh(app: App) {
    if let Err(error) = app.refresh_extension().await {
        eprintln!("The extension cannot be renewed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_carries_a_whole_extension() {
        for name in [
            "manifest.json",
            "popup.html",
            "popup.js",
            "page.js",
            "worker.js",
            "icons/128.png",
            "_locales/en/messages.json",
            "_locales/es/messages.json",
        ] {
            let file = FILES.iter().find(|(file, _)| *file == name);
            assert!(file.is_some_and(|(_, bytes)| !bytes.is_empty()), "{name}");
        }
    }
}
