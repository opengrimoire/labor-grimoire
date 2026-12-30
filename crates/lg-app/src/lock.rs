//! One app for each folder of data. The first one holds a lock, and a second start only knocks on its door.

use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;

/// The app that uses the folder holds a lock on this file. The system releases it when the app ends in any way.
const LOCK: &str = "labor.lock";

/// The lock of a folder.
#[derive(Debug)]
pub(crate) struct Lock(File);

impl Drop for Lock {
    /// A process that starts at this moment has a copy of the file until its own program runs. To close the file here
    /// would leave the lock to that copy.
    fn drop(&mut self) {
        // If this fails, the file closes right after, and that also ends the lock when nobody has a copy.
        let _ = self.0.unlock();
    }
}

/// Takes the lock of a folder, or returns nothing when another app has it.
pub(crate) fn lock(folder: &Path) -> io::Result<Option<Lock>> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(LOCK))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Lock(file))),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn a_lock_ends_even_when_a_new_process_still_has_a_copy_of_its_file() {
        let folder = tempfile::tempdir().expect("a folder");
        let first = lock(folder.path()).expect("a file").expect("the lock");
        let copy = first.0.try_clone().expect("a copy");
        assert!(lock(folder.path()).expect("a file").is_none());
        drop(first);
        assert!(lock(folder.path()).expect("a file").is_some());
        drop(copy);
    }
}
