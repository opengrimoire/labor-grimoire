//! The way between the browser extension and the open app: the messages, their limits, and the door of the app. The
//! browser starts the small program of this crate, which only carries messages. It knows no data of the person.

mod door;
mod extension;
pub mod frame;
mod message;
mod serve;
mod waiting;

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub use door::{Door, Visit, VisitError, Visitor, knock, visit};
pub use extension::{DEVELOPMENT, EXTENSION, Extension, RELEASE};
pub use message::{Answer, Failure, FoundJob, Outcome, Request, VERSION};
pub use serve::serve;
pub use waiting::{MOST_WAITING, WaitError, Waiting, leave, waiting};

/// The part of the folder of the data that belongs to the browser: the program, the door and the waiting jobs.
#[must_use]
pub fn browser_folder(data: &Path) -> PathBuf {
    data.join("browser")
}

/// Removes everything in the folder of the browser, also the jobs that wait, but not the door of an open app. It tries
/// each part, also when another one fails.
///
/// # Errors
///
/// Fails if something stays, for example a program that Windows runs.
pub fn clear_browser_folder(data: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(browser_folder(data)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    let mut done = Ok(());
    for entry in entries {
        let entry = entry?;
        if door::FILES.iter().any(|file| entry.file_name() == *file) {
            continue;
        }
        done = done.and(if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())
        } else {
            fs::remove_file(entry.path())
        });
    }
    done
}

/// A text that nobody can guess.
fn random_text() -> io::Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)?;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // A text takes everything.
        let _ = write!(text, "{byte:02x}");
    }
    Ok(text)
}
