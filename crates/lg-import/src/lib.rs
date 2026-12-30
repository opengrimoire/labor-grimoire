//! Reads CV files into drafts of facts. A file is hostile data: every reader has limits, and nothing here runs a file.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::time::Instant;

mod archive;
mod arranged;
pub mod dates;
mod details;
mod docx;
pub mod draft;
mod gather;
pub mod incoming;
pub mod json_resume;
mod layout;
mod linkedin;
mod pdf;
mod rules;
pub mod sheet;
mod text;

pub use arranged::arranged;
use lg_core::incoming::Incoming;
use serde::{Deserialize, Serialize};
use sheet::Sheet;

/// The largest file, in bytes.
pub const FILE_BYTES: usize = 20 * 1024 * 1024;

/// The most text of a file, in bytes. A page full of text has about 6,000.
const LETTERS: usize = 400_000;

/// Why a file cannot be read. The interface explains each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum ImportError {
    /// It has more bytes than a CV needs.
    #[error("the file is too large")]
    TooLarge,
    /// It has more pages or text than a CV needs.
    #[error("the document is too long")]
    TooLong,
    /// It is not a PDF, a DOCX, a text, a JSON Resume or an archive of LinkedIn.
    #[error("the type of file is not supported")]
    Unsupported,
    /// It says that it is of a type, and its content is broken.
    #[error("the file is damaged")]
    Damaged,
    /// It needs a password.
    #[error("the file needs a password")]
    Locked,
    /// It has only images.
    #[error("the file has no text")]
    NoText,
}

/// Reads everything that a file says about a person.
///
/// # Errors
///
/// Fails as [`read`].
pub fn bring(bytes: &[u8]) -> Result<Incoming, ImportError> {
    if bytes.len() > FILE_BYTES {
        return Err(ImportError::TooLarge);
    }
    if let Some(found) = guarded(|| linkedin::read(bytes))? {
        return Ok(found);
    }
    if let Ok(text) = std::str::from_utf8(bytes)
        && json_resume::is_json(text)
    {
        return json_resume::read(text);
    }
    read(bytes).map(|sheet| incoming::incoming(&sheet))
}

/// Reads the lines of a file. Its first bytes tell the type, and not its name.
///
/// # Errors
///
/// Fails if the file is of another type, is broken, needs a password, has no text, or passes a limit.
pub fn read(bytes: &[u8]) -> Result<Sheet, ImportError> {
    if bytes.len() > FILE_BYTES {
        return Err(ImportError::TooLarge);
    }
    let start = &bytes[..bytes.len().min(1024)];
    let sheet = if start.windows(5).any(|window| window == b"%PDF-") {
        guarded(|| pdf::read(bytes, Instant::now() + pdf::LONGEST))
    } else if start.starts_with(archive::START) {
        guarded(|| docx::read(bytes))
    } else if start.starts_with(b"{\\rtf") || start.contains(&0) {
        Err(ImportError::Unsupported)
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| ImportError::Unsupported)?;
        read_text(text)
    }?;
    let letters: usize = sheet
        .lines
        .iter()
        .flat_map(|line| &line.spans)
        .map(|span| span.text.len())
        .sum();
    if letters > LETTERS {
        return Err(ImportError::TooLong);
    }
    Ok(sheet)
}

/// Reads the lines of a pasted text.
///
/// # Errors
///
/// Fails if the text is empty or passes the limit.
pub fn read_text(text: &str) -> Result<Sheet, ImportError> {
    if text.len() > LETTERS {
        return Err(ImportError::TooLong);
    }
    let sheet = text::read(text);
    if sheet.lines.is_empty() {
        return Err(ImportError::NoText);
    }
    Ok(sheet)
}

/// A broken file can make a library stop with a panic. For the person it is only a damaged file. A reader that stops a
/// library on purpose, with [`stop`], says why.
fn guarded<T>(read: impl FnOnce() -> Result<T, ImportError>) -> Result<T, ImportError> {
    catch_unwind(AssertUnwindSafe(read)).unwrap_or_else(|reason| {
        Err(reason
            .downcast_ref::<ImportError>()
            .copied()
            .unwrap_or(ImportError::Damaged))
    })
}

/// Leaves a library that calls back and has no other way to stop. It is not a panic, so it writes nothing to the log.
fn stop(reason: ImportError) -> ! {
    resume_unwind(Box::new(reason))
}
