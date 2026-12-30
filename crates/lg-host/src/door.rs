//! Where the open app hears other programs of the same person: a second start, and the one that the browser starts.
//!
//! The app writes a private file with the address and two secrets each time that it opens the door. The visitor shows
//! that it read the file, and so does the app, because somebody else can take an address that a closed app left. A
//! program of the same person that can read this file can read the data of the app too, and nothing here can stop it.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Error as JsonError;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::{error::Elapsed, sleep, timeout};

use crate::frame::{self, FrameError};
use crate::{browser_folder, random_text};

/// How long a visitor can take to say who it is.
const LONGEST_GREETING: Duration = Duration::from_secs(2);
/// The first app may still be starting when the second one knocks.
const LONGEST_KNOCK: Duration = Duration::from_secs(5);
const NEXT_KNOCK: Duration = Duration::from_millis(100);
/// Bytes in the private file. It has much less.
const LARGEST_KEY: u64 = 4096;
/// The private file of the door.
const KEY: &str = "door.json";
/// The socket of the door on Unix. The folder is private, so other people cannot reach it. The path of a folder is not
/// always a text, so the private file has only this name.
#[cfg(unix)]
const SOCKET: &str = "labor.sock";
/// What belongs to the door in the folder of the browser.
#[cfg(unix)]
pub(crate) const FILES: &[&str] = &[KEY, SOCKET];
/// What belongs to the door in the folder of the browser.
#[cfg(windows)]
pub(crate) const FILES: &[&str] = &[KEY];

/// What the private file says.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    /// Where the door is, as the system names it.
    address: String,
    /// Shows that the visitor read the file.
    token: String,
    /// Shows that the app wrote the file.
    reply: String,
}

impl Key {
    fn file(data: &Path) -> PathBuf {
        browser_folder(data).join(KEY)
    }

    fn read(data: &Path) -> io::Result<Self> {
        let mut bytes = Vec::new();
        fs::File::open(Self::file(data))?
            .take(LARGEST_KEY)
            .read_to_end(&mut bytes)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Writes the file whole or not at all. On Unix only the person can read it, and on Windows it has the rights of
    /// the folder, which is in the private part of the person.
    fn write(&self, data: &Path) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(browser_folder(data))?;
        file.write_all(&serde_json::to_vec(self)?)?;
        file.persist(Self::file(data))
            .map_err(|error| error.error)?;
        Ok(())
    }
}

/// Why somebody comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visit {
    /// The person started the app again.
    Knock,
    /// The extension has one request.
    Browser,
}

/// The first message of a visitor. It is the same in every version, so a new app can knock on an old one.
#[derive(Serialize, Deserialize)]
struct Greeting {
    token: String,
    visit: Visit,
}

/// The first message of the app.
#[derive(Serialize, Deserialize)]
struct Welcome {
    reply: String,
}

/// A visit that did not happen.
#[derive(Debug, thiserror::Error)]
pub enum VisitError {
    /// No app is open, or the connection does not work.
    #[error("the door does not work: {0}")]
    Door(#[from] io::Error),
    /// A message did not go through.
    #[error(transparent)]
    Frame(#[from] FrameError),
    /// The first message has something else.
    #[error("the first message cannot be read: {0}")]
    Message(#[from] JsonError),
    /// The other side does not know what the private file says.
    #[error("the other side is a stranger")]
    Stranger,
    /// The other side is silent.
    #[error("the other side does not answer")]
    Silent(#[from] Elapsed),
}

/// The door of the open app. Only the app that holds the lock of the folder may open it.
pub struct Door {
    listener: system::Listener,
    key: Key,
}

impl Door {
    /// Opens the door of a folder, with new secrets.
    ///
    /// # Errors
    ///
    /// Fails if the system cannot create it. The app works without it.
    pub fn open(data: &Path) -> io::Result<Self> {
        fs::create_dir_all(browser_folder(data))?;
        let (listener, address) = system::listen(data)?;
        let key = Key {
            address,
            token: random_text()?,
            reply: random_text()?,
        };
        key.write(data)?;
        Ok(Self { listener, key })
    }

    /// Waits for the next visitor. It can still be a stranger.
    ///
    /// # Errors
    ///
    /// Fails if the door does not work any more.
    pub async fn next(&mut self) -> io::Result<Visitor> {
        Ok(Visitor {
            stream: system::accept(&mut self.listener).await?,
            token: self.key.token.clone(),
            reply: self.key.reply.clone(),
        })
    }
}

/// Somebody at the door.
pub struct Visitor {
    stream: system::Visitor,
    token: String,
    reply: String,
}

impl Visitor {
    /// Lets the visitor in when it knows the token, and gives why it comes. A stranger hears nothing.
    ///
    /// # Errors
    ///
    /// Fails if it is a stranger, or silent for too long.
    pub async fn welcome(
        self,
    ) -> Result<(Visit, impl AsyncRead + AsyncWrite + Unpin + Send), VisitError> {
        let Self {
            mut stream,
            token,
            reply,
        } = self;
        let visit = timeout(LONGEST_GREETING, async {
            let greeting: Greeting = read(&mut stream).await?;
            if !is_same(&greeting.token, &token) {
                return Err(VisitError::Stranger);
            }
            write(&mut stream, &Welcome { reply }).await?;
            Ok(greeting.visit)
        })
        .await??;
        Ok((visit, stream))
    }
}

/// Goes to the open app of a folder, and gives a stream to it once both sides know each other.
///
/// # Errors
///
/// Fails if no app is open, or somebody else has its address.
pub async fn visit(
    data: &Path,
    visit: Visit,
) -> Result<impl AsyncRead + AsyncWrite + Unpin + Send + use<>, VisitError> {
    let key = Key::read(data)?;
    timeout(LONGEST_GREETING, async {
        let mut stream = system::connect(data, &key.address).await?;
        let token = key.token;
        write(&mut stream, &Greeting { token, visit }).await?;
        let welcome: Welcome = read(&mut stream).await?;
        if !is_same(&welcome.reply, &key.reply) {
            return Err(VisitError::Stranger);
        }
        Ok(stream)
    })
    .await?
}

/// Tells the app that uses the folder to show its window.
///
/// # Errors
///
/// Fails if no app answers in time.
pub async fn knock(data: &Path) -> Result<(), VisitError> {
    let knocks = async {
        // The app can write new secrets at any moment of its start, so each try reads them again.
        while visit(data, Visit::Knock).await.is_err() {
            sleep(NEXT_KNOCK).await;
        }
    };
    Ok(timeout(LONGEST_KNOCK, knocks).await?)
}

async fn read<T: for<'a> Deserialize<'a>>(
    stream: &mut (impl AsyncRead + Unpin),
) -> Result<T, VisitError> {
    let bytes = frame::read(stream).await?;
    let bytes = bytes.ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))?;
    Ok(serde_json::from_slice(&bytes)?)
}

async fn write(
    stream: &mut (impl AsyncWrite + Unpin),
    message: &impl Serialize,
) -> Result<(), VisitError> {
    Ok(frame::write(stream, &serde_json::to_vec(message)?).await?)
}

/// Compares two secrets in a time that does not depend on where they differ.
fn is_same(one: &str, other: &str) -> bool {
    one.len() == other.len()
        && one
            .bytes()
            .zip(other.bytes())
            .fold(0, |difference, (one, other)| difference | (one ^ other))
            == 0
}

#[cfg(unix)]
mod system {
    use std::io;
    use std::path::Path;

    use tokio::net::{UnixListener, UnixStream};

    use super::SOCKET;

    pub type Listener = UnixListener;
    pub type Visitor = UnixStream;

    pub fn listen(data: &Path) -> io::Result<(Listener, String)> {
        let path = data.join(SOCKET);
        // An app that crashed leaves its socket behind.
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        Ok((UnixListener::bind(path)?, SOCKET.to_owned()))
    }

    pub async fn accept(listener: &mut Listener) -> io::Result<Visitor> {
        let (stream, _) = listener.accept().await?;
        Ok(stream)
    }

    pub async fn connect(data: &Path, _address: &str) -> io::Result<UnixStream> {
        UnixStream::connect(data.join(SOCKET)).await
    }
}

#[cfg(windows)]
mod system {
    use std::io;
    use std::path::Path;
    use std::time::Duration;

    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };
    use tokio::time::sleep;

    use crate::random_text;

    pub type Visitor = NamedPipeServer;

    /// `ERROR_PIPE_BUSY`: every pipe with this name has a visitor.
    const BUSY: i32 = 231;
    const NEXT_TRY: Duration = Duration::from_millis(20);

    pub struct Listener {
        address: String,
        pipe: NamedPipeServer,
    }

    /// Pipes have no folders and everybody sees their names, so each start has another one.
    pub fn listen(_data: &Path) -> io::Result<(Listener, String)> {
        let address = format!(r"\\.\pipe\org.opengrimoire.labor-{}", random_text()?);
        let pipe = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(&address)?;
        let listener = Listener {
            address: address.clone(),
            pipe,
        };
        Ok((listener, address))
    }

    pub async fn accept(listener: &mut Listener) -> io::Result<Visitor> {
        listener.pipe.connect().await?;
        // The next one is ready before this one closes, so the name is always taken.
        let next = ServerOptions::new()
            .reject_remote_clients(true)
            .create(&listener.address)?;
        Ok(std::mem::replace(&mut listener.pipe, next))
    }

    pub async fn connect(_data: &Path, address: &str) -> io::Result<NamedPipeClient> {
        loop {
            match ClientOptions::new().open(address) {
                Err(error) if error.raw_os_error() == Some(BUSY) => sleep(NEXT_TRY).await,
                result => return result,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn both_sides_know_each_other_before_anything_else() {
        let data = tempfile::tempdir().expect("a folder");
        assert!(visit(data.path(), Visit::Browser).await.is_err());
        let mut door = Door::open(data.path()).expect("a door");
        let (came, let_in) = tokio::join!(visit(data.path(), Visit::Browser), async {
            door.next().await?.welcome().await
        });
        let mut visitor = came.expect("a stream");
        let (why, mut app) = let_in.expect("a visitor");
        assert_eq!(why, Visit::Browser);
        frame::write(&mut visitor, b"hello")
            .await
            .expect("a message");
        let heard = frame::read(&mut app).await.expect("a message");
        assert_eq!(heard.as_deref(), Some(&b"hello"[..]));
    }

    #[tokio::test]
    async fn a_stranger_hears_nothing_and_a_silent_one_does_not_stay() {
        let data = tempfile::tempdir().expect("a folder");
        let mut door = Door::open(data.path()).expect("a door");
        let key = Key::read(data.path()).expect("the key");

        let mut stranger = system::connect(data.path(), &key.address)
            .await
            .expect("a stream");
        let greeting = Greeting {
            token: key.reply.clone(),
            visit: Visit::Browser,
        };
        write(&mut stranger, &greeting).await.expect("a message");
        let result = door.next().await.expect("a visitor").welcome().await;
        assert!(matches!(result, Err(VisitError::Stranger)));
        assert!(!matches!(frame::read(&mut stranger).await, Ok(Some(_))));

        let silent = system::connect(data.path(), &key.address)
            .await
            .expect("a stream");
        let result = door.next().await.expect("a visitor").welcome().await;
        assert!(matches!(result, Err(VisitError::Silent(_))));
        drop(silent);
    }

    #[tokio::test]
    async fn an_app_that_does_not_know_the_file_is_a_stranger() {
        let data = tempfile::tempdir().expect("a folder");
        let mut door = Door::open(data.path()).expect("a door");
        door.key.reply = "somebody else".to_owned();
        let (result, _) = tokio::join!(visit(data.path(), Visit::Browser), async {
            door.next().await?.welcome().await.map(|(why, _)| why)
        });
        assert!(matches!(result, Err(VisitError::Stranger)));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_person_can_read_the_secrets() {
        use std::os::unix::fs::PermissionsExt;

        let data = tempfile::tempdir().expect("a folder");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let _guard = runtime.enter();
        let _door = Door::open(data.path()).expect("a door");
        let mode = fs::metadata(Key::file(data.path()))
            .expect("a file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
