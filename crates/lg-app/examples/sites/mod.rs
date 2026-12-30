//! An invented web for the interface in a browser. Its pages are in `fixtures/sites/`, and no request leaves.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

use jiff::{Timestamp, ToSpan};
use lg_sources::net::{Ask, Fresh, Got, Later, Refusal, Sites};
use serde::Deserialize;

/// The pages, and the list of their addresses.
const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/sites");

/// What an address does.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Says {
    /// It gives a file of the folder.
    File(String),
    /// It has too much work.
    Busy,
    /// It never answers.
    Silent,
}

/// The invented web. An address that it does not know does not exist.
pub struct Invented {
    addresses: BTreeMap<String, Says>,
}

impl Invented {
    /// Reads the list of addresses.
    pub fn read() -> Result<Self, Box<dyn Error + Send + Sync>> {
        let list = std::fs::read(Path::new(FOLDER).join("addresses.json"))?;
        Ok(Self {
            addresses: serde_json::from_slice(&list)?,
        })
    }

    fn answer(&self, ask: &Ask) -> Result<Got, Refusal> {
        match self.addresses.get(ask.address.as_str()) {
            Some(Says::File(name)) => Ok(Got::Fresh(Fresh {
                address: ask.address.clone(),
                bytes: std::fs::read(Path::new(FOLDER).join(name))
                    .map_err(|_| Refusal::NotFound)?,
                charset: None,
                mark: None,
            })),
            Some(Says::Busy) => Err(Refusal::Busy {
                until: Timestamp::now()
                    .saturating_add(1.hour())
                    .unwrap_or(Timestamp::MAX),
            }),
            Some(Says::Silent) | None => Err(Refusal::NotFound),
        }
    }
}

impl Sites for Invented {
    fn get<'a>(&'a self, ask: &'a Ask) -> Later<'a, Result<Got, Refusal>> {
        if let Some(Says::Silent) = self.addresses.get(ask.address.as_str()) {
            return Box::pin(std::future::pending());
        }
        Box::pin(std::future::ready(self.answer(ask)))
    }
}
