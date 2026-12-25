//! The reader of files as a program of its own, for the tests. The desktop app starts itself instead.

use std::process::ExitCode;

fn main() -> ExitCode {
    lg_app::read_file()
}
