//! Files are read in another process with little memory and time. A file that breaks the reader does not touch the app.

mod limits;

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use lg_core::incoming::Incoming;
use lg_import::{FILE_BYTES, ImportError};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::timeout;

/// The app starts itself with this argument to read a file.
pub const READ_FILE: &str = "--read-file";

/// The longest wait for the answer. The readers stop themselves before it.
const LONGEST: Duration = Duration::from_secs(15);
/// The most bytes of an answer. It has the text of the file about three times, as JSON.
const ANSWER_BYTES: usize = 8 * 1024 * 1024;
/// The memory for a file with many parts inside others. The first thread of a process on Windows has less.
const STACK_BYTES: usize = 16 * 1024 * 1024;
/// The exit code of a reader that could not limit itself, so it read nothing.
const NO_LIMITS: u8 = 3;

/// What the reader prints.
type Answer = Result<Incoming, ImportError>;

/// Why a file was not read.
#[derive(Debug, Error)]
pub enum ReaderError {
    /// The file is the reason.
    #[error(transparent)]
    File(#[from] ImportError),
    /// The system is the reason.
    #[error("the reader of files could not start: {0}")]
    Start(#[from] io::Error),
}

/// The program that reads files, one at a time.
#[derive(Debug)]
pub struct Reader {
    /// Nothing means this program.
    program: Option<PathBuf>,
    arguments: Vec<OsString>,
    longest: Duration,
    turn: Mutex<()>,
}

impl Reader {
    /// A reader that is another program. It has to call [`read_file`].
    #[must_use]
    pub fn new(program: PathBuf) -> Self {
        Self {
            program: Some(program),
            arguments: vec![READ_FILE.into()],
            longest: LONGEST,
            turn: Mutex::new(()),
        }
    }

    /// The app itself is the reader. Its `main` has to call [`read_file`] when it gets [`READ_FILE`].
    pub(crate) fn of_this_program() -> Self {
        Self {
            program: None,
            arguments: vec![READ_FILE.into()],
            longest: LONGEST,
            turn: Mutex::new(()),
        }
    }

    /// Reads a file, or a pasted text as the bytes of a file.
    pub(crate) async fn read(&self, bytes: &[u8]) -> Result<Incoming, ReaderError> {
        if bytes.len() > FILE_BYTES {
            return Err(ImportError::TooLarge.into());
        }
        let program = match &self.program {
            Some(program) => program.clone(),
            None => std::env::current_exe()?,
        };
        let _turn = self.turn.lock().await;
        let mut command = Command::new(program);
        command
            .args(&self.arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(limits::NO_WINDOW);
        let mut child = command.spawn()?;
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(io::Error::other("the reader has no pipes").into());
        };
        let mut answer = Vec::new();
        let exchange = async {
            let send = async move {
                // A reader that already knows its answer closes the pipe, so an error here says nothing.
                let _ = input.write_all(bytes).await;
            };
            let mut output = output.take(ANSWER_BYTES as u64 + 1);
            let (_, received) = tokio::join!(send, output.read_to_end(&mut answer));
            // The end of the pipe also ends a reader that still writes.
            drop(output);
            received?;
            child.wait().await
        };
        let finished = timeout(self.longest, exchange).await;
        let Ok(status) = finished else {
            // Dropping the child would also end it, but then nobody waits until it is gone.
            child.kill().await?;
            return Err(ImportError::TooLong.into());
        };
        let status = status?;
        if status.code() == Some(i32::from(NO_LIMITS)) {
            return Err(io::Error::other("the system does not limit its memory").into());
        }
        if answer.len() > ANSWER_BYTES {
            return Err(ImportError::TooLong.into());
        }
        if !status.success() {
            return Err(ImportError::Damaged.into());
        }
        let answer: Answer = serde_json::from_slice(&answer).map_err(|_| ImportError::Damaged)?;
        Ok(answer?)
    }
}

/// The whole work of the reader process: it limits itself, reads a file from its input and prints what it says.
#[must_use]
pub fn read_file() -> ExitCode {
    if let Err(error) = limits::apply() {
        eprintln!("The reader has no limits: {error}");
        return ExitCode::from(NO_LIMITS);
    }
    let reader = std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(answer);
    let result = reader.and_then(|thread| {
        thread
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("the reader stopped")))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("The file cannot be read: {error}");
            ExitCode::FAILURE
        }
    }
}

fn answer() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let answer: Answer = lg_import::bring(&bytes);
    let mut output = io::stdout().lock();
    output.write_all(&serde_json::to_vec(&answer)?)?;
    output.flush()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn program(path: &str, arguments: &[&str], longest: Duration) -> Reader {
        Reader {
            program: Some(PathBuf::from(path)),
            arguments: arguments.iter().map(OsString::from).collect(),
            longest,
            turn: Mutex::new(()),
        }
    }

    #[tokio::test]
    async fn a_reader_that_never_answers_ends() {
        let reader = program("/bin/sleep", &["60"], Duration::from_millis(200));
        let result = reader.read(b"text").await;
        assert!(matches!(
            result,
            Err(ReaderError::File(ImportError::TooLong))
        ));
    }

    #[tokio::test]
    async fn an_answer_without_end_is_too_long() {
        let reader = program("/bin/cat", &["/dev/zero"], LONGEST);
        let result = reader.read(b"text").await;
        assert!(matches!(
            result,
            Err(ReaderError::File(ImportError::TooLong))
        ));
    }

    #[tokio::test]
    async fn an_answer_of_another_shape_is_a_damaged_file() {
        // It sends the text back as it is.
        let reader = program("/bin/cat", &[], LONGEST);
        let result = reader.read(b"{\"Ok\":{\"lines\":1}}").await;
        assert!(matches!(
            result,
            Err(ReaderError::File(ImportError::Damaged))
        ));
    }

    #[tokio::test]
    async fn a_missing_reader_is_not_the_fault_of_the_file() {
        let reader = program("/nowhere/reader", &[], LONGEST);
        assert!(matches!(
            reader.read(b"text").await,
            Err(ReaderError::Start(_))
        ));
    }
}
