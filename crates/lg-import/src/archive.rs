//! A ZIP file with limits. Its own numbers are not trusted.

use std::borrow::Cow;
use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::ImportError;

/// The most files inside one archive.
const PARTS: usize = 2_000;

/// The most bytes that all the parts can have together, without compression.
pub(crate) const BYTES: u64 = 16 * 1024 * 1024;

/// How a ZIP file begins.
pub(crate) const START: &[u8] = b"PK\x03\x04";

pub(crate) struct Archive<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    /// The bytes that the parts can still use.
    left: u64,
}

impl<'a> Archive<'a> {
    pub(crate) fn open(bytes: &'a [u8]) -> Result<Self, ImportError> {
        let zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ImportError::Damaged)?;
        if zip.len() > PARTS {
            return Err(ImportError::TooLarge);
        }
        Ok(Self { zip, left: BYTES })
    }

    /// The names of the parts in order. The app looks for plain names, so it leaves out one that it cannot read.
    pub(crate) fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .zip
            .file_names()
            .filter_map(Result::ok)
            .map(Cow::into_owned)
            .collect();
        names.sort();
        names
    }

    /// Reads one part as a text.
    pub(crate) fn part(&mut self, name: &str) -> Result<Option<String>, ImportError> {
        let file = match self.zip.by_name(name) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(ImportError::Damaged),
        };
        let mut bytes = Vec::new();
        file.take(self.left + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ImportError::Damaged)?;
        self.left = self
            .left
            .checked_sub(bytes.len() as u64)
            .ok_or(ImportError::TooLarge)?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }
}
