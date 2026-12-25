//! The bytes of a file on their way from the interface.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::de::{Deserialize, Deserializer, Error, Visitor};

/// The content of a file. The interface sends it as Base64, because a command is JSON.
#[derive(Clone, PartialEq, Eq)]
pub struct FileBytes(Vec<u8>);

impl AsRef<[u8]> for FileBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for FileBytes {
    /// A file is private, so only its size is visible.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "FileBytes({} bytes)", self.0.len())
    }
}

impl<'de> Deserialize<'de> for FileBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Base64;

        impl Visitor<'_> for Base64 {
            type Value = FileBytes;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a file as Base64")
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<FileBytes, E> {
                STANDARD
                    .decode(text)
                    .map(FileBytes)
                    .map_err(|_| E::custom("the file is not Base64"))
            }
        }

        deserializer.deserialize_str(Base64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_arrives_as_it_was_and_never_shows_its_content() {
        let file: FileBytes = serde_json::from_str("\"AP9QSw==\"").expect("Base64");
        assert_eq!(file.as_ref(), [0, 255, b'P', b'K']);
        assert_eq!(format!("{file:?}"), "FileBytes(4 bytes)");
        assert_eq!(
            serde_json::from_str::<FileBytes>("\"\"").ok(),
            Some(FileBytes(Vec::new()))
        );
        for wrong in ["\"AP9QSw=\"", "\"a b\"", "[0, 255]"] {
            let error = serde_json::from_str::<FileBytes>(wrong).expect_err("not Base64");
            assert!(!error.to_string().contains("AP9"), "{error}");
        }
    }
}
