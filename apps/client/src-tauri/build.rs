//! Generates the Tauri context, and the list of the files of the extension that the app carries.

use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// What `pnpm run build:web` makes from the extension, seen from this crate.
const EXTENSION: &str = "../../../extensions/chromium/dist";

fn main() -> Result<(), Box<dyn Error>> {
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join(EXTENSION);
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut files = Vec::new();
    find(&folder, "", &mut files).map_err(|error| {
        format!("the extension is not built, run `pnpm run build:web` first: {error}")
    })?;
    files.sort();
    let mut list = String::from("&[\n");
    for (name, path) in files {
        writeln!(list, "    ({name:?}, include_bytes!({path:?})),")?;
    }
    list.push(']');
    fs::write(Path::new(&env::var("OUT_DIR")?).join("extension.rs"), list)?;
    tauri_build::build();
    Ok(())
}

/// Adds the files below a folder, with their names as the extension writes them.
fn find(
    folder: &Path,
    before: &str,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("a name has strange signs")?;
        if entry.file_type()?.is_dir() {
            find(&entry.path(), &format!("{before}{name}/"), files)?;
        } else {
            files.push((format!("{before}{name}"), entry.path()));
        }
    }
    Ok(())
}
