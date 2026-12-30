//! Shows a folder or an address with the programs of the system. Only the desktop app gives the app a way to do it, so a
//! test never opens something.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

use crate::AppError;

/// How long a program has to say that it cannot do it. One that goes on after that shows what was asked.
const LONGEST_REFUSAL: Duration = Duration::from_secs(3);

/// Something that the person wants to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A file, in the window of its folder.
    File(PathBuf),
    /// A page or an email address, as [`address`](lg_jobs::address::address) writes it.
    Address(String),
}

/// Gives the program and its input for a thing to open. Without a program, nothing happens and that is fine.
type Program = dyn Fn(&Target) -> io::Result<Option<Command>> + Send + Sync;

/// How the app shows something outside of its window.
pub struct Opener(Box<Program>);

impl fmt::Debug for Opener {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Opener")
    }
}

impl Opener {
    /// Opens nothing, and says so.
    pub(crate) fn none() -> Self {
        Self::with(|_| Err(io::ErrorKind::Unsupported.into()))
    }

    /// Opens things as the desktop of the person does.
    #[must_use]
    pub fn of_this_system() -> Self {
        Self::with(|target| command(target).map(Some))
    }

    /// Opens things with other programs.
    pub fn with(
        command: impl Fn(&Target) -> io::Result<Option<Command>> + Send + Sync + 'static,
    ) -> Self {
        Self(Box::new(command))
    }

    /// Starts the program, and learns whether it refuses.
    pub(crate) async fn open(&self, target: &Target) -> Result<(), AppError> {
        self.start(target).await.map_err(AppError::Open)
    }

    async fn start(&self, target: &Target) -> io::Result<()> {
        let Some(mut command) = (self.0)(target)? else {
            return Ok(());
        };
        let mut program = command.spawn()?;
        let Ok(status) = timeout(LONGEST_REFUSAL, program.wait()).await else {
            // It can be the browser itself. Somebody has to wait for its end.
            tokio::spawn(async move { program.wait().await });
            return Ok(());
        };
        if says_enough(status?.success()) {
            Ok(())
        } else {
            Err(io::Error::other("the program of the system refused"))
        }
    }
}

/// The file manager of Windows ends with an error also after it showed the folder.
const fn says_enough(is_success: bool) -> bool {
    is_success || cfg!(windows)
}

#[cfg(not(windows))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "another system can have no program"
)]
fn command(target: &Target) -> io::Result<Command> {
    let place: OsString = match target {
        // There is no common way to select a file, so the folder has to be enough.
        Target::File(file) => file.parent().unwrap_or(file).into(),
        Target::Address(address) => address.into(),
    };
    let mut command = Command::new("xdg-open");
    command.arg(place);
    Ok(command)
}

#[cfg(windows)]
fn command(target: &Target) -> io::Result<Command> {
    // The full path, so a program with the same name in another folder never starts.
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or(io::ErrorKind::NotFound)?;
    Ok(match target {
        Target::File(file) => {
            let mut select = OsString::from("/select,\"");
            // A file name cannot have a quote on this system.
            select.push(file);
            select.push("\"");
            let mut command = Command::new(root.join("explorer.exe"));
            command.raw_arg(select);
            command
        }
        Target::Address(address) => {
            let mut command = Command::new(root.join("System32").join("rundll32.exe"));
            command.arg("url.dll,FileProtocolHandler").arg(address);
            command
        }
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn opener(program: &'static str) -> Opener {
        Opener::with(move |_| {
            let mut command = Command::new("sh");
            command.args(["-c", program]);
            Ok(Some(command))
        })
    }

    #[tokio::test]
    async fn a_program_that_refuses_is_an_error() {
        let target = Target::Address("https://example.com/".to_owned());
        assert!(opener("exit 0").open(&target).await.is_ok());
        assert!(matches!(
            opener("exit 3").open(&target).await,
            Err(AppError::Open(_))
        ));
        let missing = Opener::with(|_| Ok(Some(Command::new("lg-no-such-program"))));
        assert!(matches!(
            missing.open(&target).await,
            Err(AppError::Open(error)) if error.kind() == io::ErrorKind::NotFound
        ));
        assert!(Opener::none().open(&target).await.is_err());
        assert!(Opener::with(|_| Ok(None)).open(&target).await.is_ok());
    }

    #[test]
    fn a_target_is_one_argument_of_the_program() {
        for (target, expected) in [
            (Target::File("/a b/CV.pdf".into()), "/a b"),
            (
                Target::Address("https://example.com/?a=1&b=$(c)".to_owned()),
                "https://example.com/?a=1&b=$(c)",
            ),
        ] {
            let command = command(&target).expect("a program");
            let given: Vec<_> = command.as_std().get_args().collect();
            assert_eq!(given, [expected]);
        }
    }
}
