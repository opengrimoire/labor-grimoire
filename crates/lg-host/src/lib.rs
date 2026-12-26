//! The way between the browser extension and the open app: the messages, their limits, and the door of the app. The
//! browser starts the small program of this crate, which only carries messages. It knows no data of the person.

mod door;
mod extension;
pub mod frame;
mod message;
mod serve;
mod waiting;

use std::fmt::Write;
use std::io;
use std::path::{Path, PathBuf};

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
