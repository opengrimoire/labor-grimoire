//! The program that the browser starts for the extension. It takes no data from its arguments or its environment: the
//! folder of the data is the one where the app put it.

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use lg_host::{EXTENSION, serve};

/// The folder of the data. The program is in the part of it that belongs to the browser.
fn data() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    let data = program.parent().and_then(Path::parent);
    data.map(Path::to_path_buf)
        .ok_or_else(|| io::Error::other("the program has no folder"))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // The browser says who asks. It starts this program only for the extension that the app named to it.
    if env::args_os().nth(1) != Some(EXTENSION.origin().into()) {
        return Err("only the extension of the app can use this program".into());
    }
    let data = data()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(serve(
        &data,
        &mut tokio::io::stdin(),
        &mut tokio::io::stdout(),
    ));
    // A read of the input cannot be stopped, so nobody waits for it.
    runtime.shutdown_background();
    Ok(result?)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
