//! The files of a CV. The app opens each one again as a stranger would, before the person sends it.

use std::io::{self, Write};
use std::path::Path;

use lg_core::text::is_invisible;
use lg_document::read_back::{Difference, compare};
use lg_document::{DocumentError, docx, pdf};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::cv::spawn;
use crate::{App, AppError};

/// What a CV can be saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    /// Looks the same everywhere.
    Pdf,
    /// For Word, so the person can edit it.
    Docx,
}

impl FileKind {
    /// Both kinds.
    pub const ALL: [Self; 2] = [Self::Pdf, Self::Docx];

    /// The end of the file name, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
        }
    }
}

/// A finished file of a CV.
#[derive(Clone, PartialEq, Eq)]
pub struct CvFile {
    /// The suggested name: the person and "CV".
    pub name: String,
    /// The content.
    pub bytes: Vec<u8>,
    /// The text that a machine reads in it, in its order.
    pub text: String,
    /// The first place where that text is not the one of the CV. It is an error of the app, and never of the person.
    pub difference: Option<Difference>,
}

/// What a machine reads in a file of a CV.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CvText {
    /// The text, in the order of the file.
    pub text: String,
    /// The first place where it is not the one of the CV.
    pub difference: Option<Difference>,
}

impl From<CvFile> for CvText {
    fn from(file: CvFile) -> Self {
        Self {
            text: file.text,
            difference: file.difference,
        }
    }
}

/// Bytes that a file name may have. The systems allow 255, and the rest is for a number that they add.
const LONGEST_NAME: usize = 200;

/// A name that every system accepts.
fn file_name(person: &str, kind: FileKind) -> String {
    let is_forbidden =
        |sign: char| sign.is_control() || is_invisible(sign) || r#"<>:"/\|?*"#.contains(sign);
    let mut clean = person.replace(is_forbidden, " ");
    clean.truncate(clean.floor_char_boundary(LONGEST_NAME));
    let words: Vec<&str> = clean.split_whitespace().chain(["CV"]).collect();
    // A name that starts with a dot is hidden.
    let name = words.join(" ");
    let name = name.trim_start_matches(['.', ' ']);
    format!("{}.{}", name, kind.extension())
}

impl CvFile {
    /// Writes the file. When something fails, a file that was there before is still whole.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be written or the disk is full.
    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        let folder = path.parent().unwrap_or(Path::new(""));
        let write = || -> io::Result<()> {
            let mut file = NamedTempFile::new_in(folder)?;
            file.write_all(&self.bytes)?;
            file.as_file().sync_all()?;
            file.persist(path)?;
            Ok(())
        };
        write().map_err(AppError::Save)
    }
}

impl App {
    /// The text that a machine reads in the CV for a job.
    ///
    /// # Errors
    ///
    /// Fails as [`App::cv_file`].
    pub async fn cv_text(&self, id: &str, kind: FileKind) -> Result<CvText, AppError> {
        Ok(self.cv_file(id, kind).await?.into())
    }

    /// Makes a file of the CV for a job, and reads it back.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, or if the file cannot be made or read at all.
    pub async fn cv_file(&self, id: &str, kind: FileKind) -> Result<CvFile, AppError> {
        let document = self.cv(id).await?.document;
        spawn(move || {
            let bytes = match kind {
                FileKind::Pdf => pdf::write(&document)?.bytes,
                FileKind::Docx => docx::write(&document)?,
            };
            let (text, difference) = compare(&document, &bytes).map_err(|error| {
                DocumentError::Write(format!("it does not open again: {error}"))
            })?;
            Ok(CvFile {
                name: file_name(&document.name, kind),
                bytes,
                text,
                difference,
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_works_on_every_system() {
        let pdf = |name| file_name(name, FileKind::Pdf);
        assert_eq!(pdf("Lucía Ferrer"), "Lucía Ferrer CV.pdf");
        assert_eq!(file_name("Ana", FileKind::Docx), "Ana CV.docx");
        assert_eq!(pdf(""), "CV.pdf");
        assert_eq!(pdf("../../Ana\\ <b>\u{202e}\n"), "Ana b CV.pdf");
        assert_eq!(pdf("..."), "CV.pdf");
        let long = pdf(&"ñ".repeat(4000));
        assert!(
            long.ends_with("ñ CV.pdf") && long.len() < 255,
            "{}",
            long.len()
        );
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("Ana CV.pdf");
        let file = |text: &str| CvFile {
            name: String::new(),
            bytes: text.as_bytes().to_vec(),
            text: String::new(),
            difference: None,
        };
        file("one").save(&path).expect("a file");
        file("two").save(&path).expect("a file in its place");
        assert_eq!(std::fs::read(&path).expect("the file"), b"two");
        let missing = folder.path().join("gone").join("Ana CV.pdf");
        assert!(matches!(
            file("three").save(&missing),
            Err(AppError::Save(_))
        ));
        let left = std::fs::read_dir(folder.path())
            .expect("the folder")
            .count();
        assert_eq!(left, 1);
    }
}
