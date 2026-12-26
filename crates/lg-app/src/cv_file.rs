//! The files of a CV. The app opens each one again as a stranger would, before the person sends it.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use lg_core::language::Language;
use lg_core::text::is_invisible;
use lg_document::model::{Document, Kind};
use lg_document::read_back::{Difference, compare};
use lg_document::{DocumentError, docx, pdf};
use serde::{Deserialize, Serialize};
use tempfile::{NamedTempFile, PersistError};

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
    /// The document that it was made from, as [`Document::revision`](lg_document::model::Document::revision) names it.
    pub revision: String,
    /// What it is.
    pub kind: FileKind,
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

/// A CV that is on the disk now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SavedCv {
    /// The document that it was made from. The CV on the screen has the same one, unless it changed.
    pub revision: String,
    /// The name of the file, without its folder.
    pub name: String,
    /// The first place where the file does not say what the CV says.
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

/// The start of the name of a file that is not finished.
pub(crate) const UNFINISHED: &str = ".lg-unfinished-";

/// Files with the same name before the app gives up.
const MOST_NUMBERS: usize = 1000;

/// Writes a file in the place of the one that is there. A failure leaves the old one.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    unfinished(path, bytes)?.persist(path)?;
    Ok(())
}

/// The whole content on the disk, beside the place where it goes.
pub(crate) fn unfinished(path: &Path, bytes: &[u8]) -> io::Result<NamedTempFile> {
    let mut file = new_file(path.parent().unwrap_or(Path::new("")))?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

/// A file with a name of its own in this folder. Others can read it as any file that the person saves, and not only the
/// person, which is the rule for temporary files.
#[cfg(unix)]
fn new_file(folder: &Path) -> io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;
    tempfile::Builder::new()
        .prefix(UNFINISHED)
        .permissions(std::fs::Permissions::from_mode(0o666))
        .tempfile_in(folder)
}

/// A file with a name of its own in this folder. It gets the permissions of the folder.
#[cfg(not(unix))]
fn new_file(folder: &Path) -> io::Result<NamedTempFile> {
    tempfile::Builder::new()
        .prefix(UNFINISHED)
        .tempfile_in(folder)
}

/// What a file with a name of [`file_name`] is. Another name gives nothing.
pub(crate) fn named(name: &str) -> Option<(Kind, FileKind)> {
    let (stem, extension) = name.rsplit_once('.')?;
    let kind = FileKind::ALL
        .into_iter()
        .find(|kind| kind.extension() == extension)?;
    let is = |document: Kind| {
        [Language::Es, Language::En].into_iter().any(|language| {
            stem.strip_suffix(document.word(language))
                .is_some_and(|person| person.is_empty() || person.ends_with(' '))
        })
    };
    [Kind::Cv, Kind::Letter]
        .into_iter()
        .find(|document| is(*document))
        .map(|document| (document, kind))
}

/// A name that every system accepts.
fn file_name(person: &str, word: &str, kind: FileKind) -> String {
    let is_forbidden =
        |sign: char| sign.is_control() || is_invisible(sign) || r#"<>:"/\|?*"#.contains(sign);
    let mut clean = person.replace(is_forbidden, " ");
    clean.truncate(clean.floor_char_boundary(LONGEST_NAME));
    let words: Vec<&str> = clean.split_whitespace().chain([word]).collect();
    // A name that starts with a dot is hidden.
    let name = words.join(" ");
    let name = name.trim_start_matches(['.', ' ']);
    format!("{}.{}", name, kind.extension())
}

impl CvFile {
    /// Makes a file of a document, and reads it back.
    pub(crate) fn of(document: &Document, kind: FileKind) -> Result<Self, DocumentError> {
        let bytes = match kind {
            FileKind::Pdf => pdf::write(document)?.bytes,
            FileKind::Docx => docx::write(document)?,
        };
        let (text, difference) = compare(document, &bytes)
            .map_err(|error| DocumentError::Write(format!("it does not open again: {error}")))?;
        Ok(Self {
            revision: document.revision()?,
            kind,
            name: file_name(&document.name, document.kind.word(document.language), kind),
            bytes,
            text,
            difference,
        })
    }

    /// Writes the file, and returns where it is. When something fails, a file that was there before is still whole.
    ///
    /// A name without the end of its kind gets it. Nobody was asked about a file with that longer name, so it is never
    /// replaced, and the new one gets a number.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be written, the disk is full or another program holds the file.
    pub fn save(&self, path: &Path) -> Result<PathBuf, AppError> {
        self.write(path).map_err(AppError::Save)
    }

    pub(crate) fn write(&self, path: &Path) -> io::Result<PathBuf> {
        write_named(path, &self.bytes, self.kind.extension())
    }
}

/// Writes a file whose name ends with `end`, as [`CvFile::save`] says.
pub(crate) fn write_named(path: &Path, bytes: &[u8], end: &str) -> io::Result<PathBuf> {
    let mut file = unfinished(path, bytes)?;
    if path
        .extension()
        .is_some_and(|given| given.eq_ignore_ascii_case(end))
    {
        file.persist(path)?;
        return Ok(path.to_owned());
    }
    for number in 1..=MOST_NUMBERS {
        let mut name = path.file_name().unwrap_or_default().to_owned();
        if number > 1 {
            name.push(format!(" {number}"));
        }
        name.push(format!(".{end}"));
        let longer = path.with_file_name(name);
        match file.persist_noclobber(&longer) {
            Ok(_) => return Ok(longer),
            Err(PersistError { error, file: same })
                if error.kind() == io::ErrorKind::AlreadyExists =>
            {
                file = same;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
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
        spawn(move || CvFile::of(&document, kind)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_works_on_every_system() {
        let pdf = |name| file_name(name, "CV", FileKind::Pdf);
        assert_eq!(pdf("Lucía Ferrer"), "Lucía Ferrer CV.pdf");
        let letter = file_name("Lucía Ferrer", "Carta de presentación", FileKind::Docx);
        assert_eq!(letter, "Lucía Ferrer Carta de presentación.docx");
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
    fn a_name_says_what_a_file_is() {
        for person in ["", "Lucía Ferrer", "Ana CV", "Cover letter"] {
            for document in [Kind::Cv, Kind::Letter] {
                for language in [Language::Es, Language::En] {
                    for kind in FileKind::ALL {
                        let name = file_name(person, document.word(language), kind);
                        assert_eq!(named(&name), Some((document, kind)), "{name}");
                    }
                }
            }
        }
        for name in [
            "",
            "CV",
            "notes.pdf",
            "Ana CV.txt",
            "AnaCV.pdf",
            "CV Ana.pdf",
        ] {
            assert_eq!(named(name), None, "{name}");
        }
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("Ana CV.pdf");
        let file = |text: &str| CvFile {
            revision: String::new(),
            kind: FileKind::Pdf,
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

    #[test]
    fn a_name_without_its_end_gets_it_and_replaces_nothing() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = CvFile {
            revision: String::new(),
            kind: FileKind::Docx,
            name: String::new(),
            bytes: b"new".to_vec(),
            text: String::new(),
            difference: None,
        };
        let save = |name: &str| {
            let path = file.save(&folder.path().join(name)).expect("a file");
            path.file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(save("Ana.DOCX"), "Ana.DOCX");
        assert_eq!(save("Ana v1.2"), "Ana v1.2.docx");
        std::fs::write(folder.path().join("Ana.docx"), b"old").expect("a file");
        assert_eq!(save("Ana"), "Ana 2.docx");
        assert_eq!(save("Ana"), "Ana 3.docx");
        let old = std::fs::read(folder.path().join("Ana.docx")).expect("the file");
        assert_eq!(old, b"old");
    }

    #[cfg(unix)]
    #[test]
    fn a_saved_file_opens_for_the_same_people_as_any_other() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().expect("a folder");
        let mode = |path: &Path| {
            std::fs::metadata(path)
                .expect("a file")
                .permissions()
                .mode()
        };
        let usual = folder.path().join("usual");
        std::fs::write(&usual, b"").expect("a file");
        let file = CvFile {
            revision: String::new(),
            kind: FileKind::Pdf,
            name: String::new(),
            bytes: Vec::new(),
            text: String::new(),
            difference: None,
        };
        let saved = file.save(&folder.path().join("Ana.pdf")).expect("a file");
        assert_eq!(mode(&saved), mode(&usual));
    }
}
