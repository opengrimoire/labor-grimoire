//! The key of a model provider. It is in the storage of the system or in the memory of this app, and nowhere else.
//!
//! There is one place for one key. The secret says to which address it belongs, so a key never goes to another server,
//! also when the data of the app comes from a backup.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lg_sources::net::model::{Key, ServerAddress};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How long the storage of the system may take. The person may have to type the password of the system.
const PATIENCE: Duration = Duration::from_secs(120);

/// The name of the only secret of the app in the storage of the system.
const SECRET: &str = "model-server";

/// Where the key is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPlace {
    /// The server needs none.
    None,
    /// In the storage of the system.
    System,
    /// Only in this app, until it closes.
    Memory,
}

/// The storage of the system did not do what the app asked. It says nothing about the secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("the storage of the system does not answer")]
pub struct NoVault;

/// A place of the system for one secret. Each function can wait for the person.
pub trait Vault: Send + Sync {
    /// Reads the secret, or nothing when there is none.
    ///
    /// # Errors
    ///
    /// Fails if the system does not give it.
    fn read(&self) -> Result<Option<String>, NoVault>;

    /// Writes the secret in the place of the one before it.
    ///
    /// # Errors
    ///
    /// Fails if the system does not take it.
    fn write(&self, secret: &str) -> Result<(), NoVault>;

    /// Deletes the secret. It is good when there was none.
    ///
    /// # Errors
    ///
    /// Fails if the secret can still be there.
    fn delete(&self) -> Result<(), NoVault>;
}

/// Credential Manager on Windows and Secret Service on Linux.
#[derive(Clone, Debug)]
pub struct SystemVault {
    app: String,
}

impl SystemVault {
    /// The place for the app with this identifier.
    #[must_use]
    pub fn new(app: &str) -> Self {
        Self {
            app: app.to_owned(),
        }
    }

    fn entry(&self) -> Result<keyring::v1::Entry, NoVault> {
        if keyring::v1::Entry::store_status().is_err() {
            return Err(NoVault);
        }
        keyring::v1::Entry::new(&self.app, SECRET).map_err(|_| NoVault)
    }
}

// The errors of the library can hold the secret, so they end here.
impl Vault for SystemVault {
    fn read(&self) -> Result<Option<String>, NoVault> {
        match self.entry()?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(_) => Err(NoVault),
        }
    }

    fn write(&self, secret: &str) -> Result<(), NoVault> {
        self.entry()?.set_password(secret).map_err(|_| NoVault)
    }

    fn delete(&self) -> Result<(), NoVault> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::v1::Error::NoEntry) => Ok(()),
            Err(_) => Err(NoVault),
        }
    }
}

/// What the storage of the system holds. It has no `Debug`, because it has the key.
#[derive(Serialize, Deserialize)]
struct Secret {
    address: String,
    key: String,
}

/// The key of the server that the person chose.
#[derive(Clone, Default)]
pub(crate) struct Keys {
    vault: Option<Arc<dyn Vault>>,
    memory: Arc<Mutex<Option<(ServerAddress, Key)>>>,
}

impl fmt::Debug for Keys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Keys")
    }
}

impl Keys {
    /// Keys that the system stores.
    pub(crate) fn stored_in(vault: Arc<dyn Vault>) -> Self {
        Self {
            vault: Some(vault),
            ..Self::default()
        }
    }

    fn memory(&self) -> MutexGuard<'_, Option<(ServerAddress, Key)>> {
        // The lock only guards one assignment, so what it holds is whole also after a panic.
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a key in the place of the one before it, and says where it is. Without the system, it stays in the memory.
    pub(crate) async fn keep(&self, address: &ServerAddress, key: Key) -> KeyPlace {
        let secret = serde_json::to_string(&Secret {
            address: address.as_str().to_owned(),
            key: key.reveal().to_owned(),
        });
        if let (Some(vault), Ok(secret)) = (&self.vault, secret) {
            let vault = Arc::clone(vault);
            let is_late = Arc::new(AtomicBool::new(false));
            let late = Arc::clone(&is_late);
            let written = patient(move || {
                vault.write(&secret)?;
                // The person already read that the key is not in the system.
                if late.load(Ordering::SeqCst) {
                    vault.delete()?;
                }
                Ok(())
            });
            if written.await.is_ok() {
                *self.memory() = None;
                return KeyPlace::System;
            }
            is_late.store(true, Ordering::SeqCst);
        }
        *self.memory() = Some((address.clone(), key));
        KeyPlace::Memory
    }

    /// Whether the memory has the key of a server.
    pub(crate) fn remembers(&self, address: &ServerAddress) -> bool {
        let memory = self.memory();
        memory.as_ref().is_some_and(|(owner, _)| owner == address)
    }

    /// The key of a server, or nothing when it is gone or belongs to another one.
    pub(crate) async fn read(
        &self,
        place: KeyPlace,
        address: &ServerAddress,
    ) -> Result<Option<Key>, NoVault> {
        match (place, &self.vault) {
            (KeyPlace::None, _) | (KeyPlace::System, None) => Ok(None),
            (KeyPlace::Memory, _) => {
                let memory = self.memory();
                let own = memory.as_ref().filter(|(owner, _)| owner == address);
                Ok(own.map(|(_, key)| key.clone()))
            }
            (KeyPlace::System, Some(vault)) => {
                let vault = Arc::clone(vault);
                let secret = patient(move || vault.read()).await?;
                let secret = secret.and_then(|text| serde_json::from_str::<Secret>(&text).ok());
                let own = secret.filter(|secret| secret.address == address.as_str());
                Ok(own.and_then(|secret| Key::read(&secret.key).ok()))
            }
        }
    }

    /// Deletes the key everywhere.
    ///
    /// # Errors
    ///
    /// Fails if the key can still be in the storage of the system.
    pub(crate) async fn delete(&self, place: KeyPlace) -> Result<(), NoVault> {
        *self.memory() = None;
        if place == KeyPlace::System {
            self.clear_system().await
        } else {
            Ok(())
        }
    }

    /// Deletes the key of the system and keeps the one of the memory.
    ///
    /// # Errors
    ///
    /// Fails if the key can still be there, also when this app cannot use the storage of the system.
    pub(crate) async fn clear_system(&self) -> Result<(), NoVault> {
        let vault = Arc::clone(self.vault.as_ref().ok_or(NoVault)?);
        patient(move || vault.delete()).await
    }
}

/// Waits for the system on a thread of its own, but not for ever.
async fn patient<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, NoVault> + Send + 'static,
) -> Result<T, NoVault> {
    match tokio::time::timeout(PATIENCE, tokio::task::spawn_blocking(work)).await {
        Ok(Ok(done)) => done,
        Ok(Err(_)) | Err(_) => Err(NoVault),
    }
}
