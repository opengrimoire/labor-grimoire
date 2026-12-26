//! Jobs that wait in a folder while the app is closed.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::frame::LARGEST;
use crate::message::FoundJob;
use crate::{browser_folder, random_text};

/// Jobs that can wait. The app takes them all at its next start.
pub const MOST_WAITING: usize = 100;

const END: &str = "json";
/// The end of a file that the app could not use. It does not wait any more.
const ASIDE: &str = "refused";

fn folder(data: &Path) -> PathBuf {
    browser_folder(data).join("waiting")
}

/// A job that cannot wait.
#[derive(Debug, thiserror::Error)]
pub enum WaitError {
    /// Too many jobs wait already.
    #[error("{MOST_WAITING} jobs wait already")]
    Full,
    /// The folder cannot be used.
    #[error("the folder of the waiting jobs does not work: {0}")]
    Folder(#[from] io::Error),
}

/// Leaves a job for the next start of the app. The file is there whole or not at all.
///
/// # Errors
///
/// Fails if too many jobs wait or the folder cannot be used.
pub fn leave(data: &Path, job: &FoundJob) -> Result<(), WaitError> {
    let folder = folder(data);
    fs::create_dir_all(&folder)?;
    if files(&folder)?.len() >= MOST_WAITING {
        return Err(WaitError::Full);
    }
    let bytes = serde_json::to_vec(job).map_err(io::Error::from)?;
    let mut file = tempfile::NamedTempFile::new_in(&folder)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    // The names are in the order of time.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = format!("{now:016}-{}.{END}", random_text()?);
    file.persist_noclobber(folder.join(name))
        .map_err(|error| error.error)?;
    Ok(())
}

/// A job that waits. Its file stays until the app says what happened with it, so a job is not lost if the app ends
/// before it is stored.
#[derive(Debug)]
pub struct Waiting {
    file: PathBuf,
    /// The job, or why nobody can read the file.
    pub job: io::Result<FoundJob>,
}

impl Waiting {
    /// Removes the file, after the job is stored.
    ///
    /// # Errors
    ///
    /// Fails if the system cannot remove it. The job comes again at the next start.
    pub fn done(self) -> io::Result<()> {
        fs::remove_file(self.file)
    }

    /// Keeps the file under another name, because the app cannot use it. The job was the choice of the person, so it
    /// does not go away in silence.
    ///
    /// # Errors
    ///
    /// Fails if the system cannot change the name. The job comes again at the next start.
    pub fn set_aside(self) -> io::Result<()> {
        fs::rename(&self.file, self.file.with_extension(ASIDE))
    }
}

/// Gives the jobs that wait, from the oldest on. One file that cannot be read does not hold the others.
///
/// # Errors
///
/// Fails if the folder cannot be read. No folder means that nothing waits.
pub fn waiting(data: &Path) -> io::Result<Vec<Waiting>> {
    let files = match files(&folder(data)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        files => files?,
    };
    Ok(files
        .into_iter()
        .take(MOST_WAITING)
        .map(|file| Waiting {
            job: read(&file),
            file,
        })
        .collect())
}

fn read(file: &Path) -> io::Result<FoundJob> {
    let mut bytes = Vec::new();
    let most = u64::try_from(LARGEST).unwrap_or(u64::MAX);
    fs::File::open(file)?.take(most).read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// The finished files, in the order of their names. Only plain files count, and never what a link points to.
fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && path.extension().is_some_and(|end| end == END) {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(title: &str) -> FoundJob {
        FoundJob {
            title: title.to_owned(),
            ..FoundJob::default()
        }
    }

    fn titles(data: &Path) -> Vec<Option<String>> {
        let jobs = waiting(data).expect("the folder");
        jobs.into_iter()
            .map(|waiting| waiting.job.ok().map(|job| job.title))
            .collect()
    }

    #[test]
    fn a_job_waits_until_the_app_is_done_with_it() {
        let data = tempfile::tempdir().expect("a folder");
        assert!(titles(data.path()).is_empty());
        leave(data.path(), &job("Baker")).expect("a place");
        assert_eq!(titles(data.path()), [Some("Baker".to_owned())]);
        // The app ended before it stored the job, so it comes again.
        assert_eq!(titles(data.path()), [Some("Baker".to_owned())]);
        for one in waiting(data.path()).expect("the folder") {
            one.done().expect("no file");
        }
        assert!(titles(data.path()).is_empty());
    }

    #[test]
    fn a_strange_file_holds_no_job_and_an_unfinished_one_is_not_there() {
        let data = tempfile::tempdir().expect("a folder");
        leave(data.path(), &job("Baker")).expect("a place");
        let folder = folder(data.path());
        fs::write(folder.join("9.json"), "not a job").expect("a file");
        fs::write(folder.join(".tmpab"), "{").expect("a file");
        assert_eq!(titles(data.path()), [Some("Baker".to_owned()), None]);
        let strange = waiting(data.path()).expect("the folder").remove(1);
        strange.set_aside().expect("another name");
        assert_eq!(titles(data.path()), [Some("Baker".to_owned())]);
        assert!(folder.join("9.refused").is_file());
    }

    #[test]
    fn only_some_jobs_can_wait() {
        let data = tempfile::tempdir().expect("a folder");
        for _ in 0..MOST_WAITING {
            leave(data.path(), &job("Baker")).expect("a place");
        }
        let result = leave(data.path(), &job("Baker"));
        assert!(matches!(result, Err(WaitError::Full)));
    }
}
