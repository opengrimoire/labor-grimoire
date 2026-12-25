//! One app for each folder of data. The first one holds a lock and has a door, and a second start only knocks on it.

use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;
use std::time::Duration;

use tokio::time::{sleep, timeout};

/// The app that uses the folder holds a lock on this file. The system releases it when the app ends in any way.
const LOCK: &str = "labor.lock";
/// The first app may still be starting when the second one knocks.
const LONGEST_KNOCK: Duration = Duration::from_secs(5);
const NEXT_KNOCK: Duration = Duration::from_millis(100);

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

/// Where the first app hears that it was started again. Only the app that holds the lock may open it.
#[derive(Debug)]
pub struct Door(system::Listener);

impl Door {
    /// Opens the door of a folder.
    ///
    /// # Errors
    ///
    /// Fails if the system cannot create it. The app works without it.
    pub fn open(folder: &Path) -> io::Result<Self> {
        system::listen(folder).map(Self)
    }

    /// Waits until somebody starts the app again.
    ///
    /// # Errors
    ///
    /// Fails if the door does not work any more.
    pub async fn knocked(&mut self) -> io::Result<()> {
        system::accept(&mut self.0).await
    }
}

/// Tells the app that uses the folder to show its window.
///
/// # Errors
///
/// Fails if no app answers in time.
pub async fn knock(folder: &Path) -> io::Result<()> {
    let knocks = async {
        while system::connect(folder).await.is_err() {
            sleep(NEXT_KNOCK).await;
        }
    };
    Ok(timeout(LONGEST_KNOCK, knocks).await?)
}

#[cfg(unix)]
mod system {
    use std::io;
    use std::path::{Path, PathBuf};

    use tokio::net::{UnixListener, UnixStream};

    pub type Listener = UnixListener;

    /// The folder is private, so other users cannot reach it.
    fn address(folder: &Path) -> PathBuf {
        folder.join("labor.sock")
    }

    pub fn listen(folder: &Path) -> io::Result<Listener> {
        let address = address(folder);
        // An app that crashed leaves its socket behind.
        match std::fs::remove_file(&address) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        UnixListener::bind(address)
    }

    pub async fn accept(listener: &mut Listener) -> io::Result<()> {
        listener.accept().await.map(drop)
    }

    pub async fn connect(folder: &Path) -> io::Result<()> {
        UnixStream::connect(address(folder)).await.map(drop)
    }
}

#[cfg(windows)]
mod system {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::io;
    use std::path::Path;

    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};

    #[derive(Debug)]
    pub struct Listener {
        address: String,
        pipe: NamedPipeServer,
    }

    /// Pipes have no folders, so the name comes from the folder. It is the same in each start of one version.
    fn address(folder: &Path) -> String {
        let mut hasher = DefaultHasher::new();
        folder.hash(&mut hasher);
        format!(r"\\.\pipe\org.opengrimoire.labor-{:016x}", hasher.finish())
    }

    pub fn listen(folder: &Path) -> io::Result<Listener> {
        let address = address(folder);
        let pipe = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&address)?;
        Ok(Listener { address, pipe })
    }

    pub async fn accept(listener: &mut Listener) -> io::Result<()> {
        listener.pipe.connect().await?;
        // The next one is ready before this one closes, so the name is always taken.
        listener.pipe = ServerOptions::new().create(&listener.address)?;
        Ok(())
    }

    #[expect(clippy::unused_async, reason = "the other systems wait here")]
    pub async fn connect(folder: &Path) -> io::Result<()> {
        ClientOptions::new().open(address(folder)).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use crate::{App, AppError};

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

    #[tokio::test]
    async fn a_second_start_knocks_on_the_door_of_the_first() {
        let folder = tempfile::tempdir().expect("a folder");
        let first = App::open(folder.path()).await.expect("the first app");
        let second = App::open(folder.path()).await;
        assert!(matches!(second, Err(AppError::AlreadyOpen)));

        // The door may open a moment after the lock.
        let (knocked, heard) = tokio::join!(knock(folder.path()), async {
            sleep(NEXT_KNOCK).await;
            let mut door = Door::open(folder.path())?;
            door.knocked().await?;
            knock(folder.path()).await?;
            door.knocked().await
        });
        knocked.expect("an answer");
        heard.expect("two knocks");

        drop(first);
        let next = App::open(folder.path()).await.expect("the folder is free");
        Door::open(folder.path()).expect("a new door after the old one");
        drop(next);
    }
}
