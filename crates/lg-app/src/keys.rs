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
#[derive(Clone)]
pub(crate) struct Keys {
    vault: Option<Arc<dyn Vault>>,
    /// One work of the system at a time, so a slow one never lands on a newer one.
    turn: Arc<Mutex<()>>,
    memory: Arc<Mutex<Option<(ServerAddress, Key)>>>,
    patience: Duration,
}

impl fmt::Debug for Keys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Keys")
    }
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            vault: None,
            turn: Arc::default(),
            memory: Arc::default(),
            patience: PATIENCE,
        }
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

    /// The same keys, with another longest wait for the system.
    #[cfg(test)]
    pub(crate) fn waiting(self, patience: Duration) -> Self {
        Self { patience, ..self }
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
        if let Ok(secret) = secret {
            // The person already read that the key is not in the system, so a late one does not stay there.
            let undo = |vault: &dyn Vault| vault.delete();
            let written = self.patient(move |vault| vault.write(&secret), undo).await;
            if written.is_ok() {
                *self.memory() = None;
                return KeyPlace::System;
            }
        }
        *self.memory() = Some((address.clone(), key));
        KeyPlace::Memory
    }

    /// Puts the old key back, after the app could not note the place of a new one. What the system refuses here is lost,
    /// and the app then says that the key is gone.
    pub(crate) async fn put_back(
        &self,
        place: KeyPlace,
        old_place: KeyPlace,
        old: Option<(ServerAddress, Key)>,
    ) {
        self.forget();
        match (place, old_place, old) {
            (KeyPlace::System, KeyPlace::System, Some((address, key))) => {
                self.keep(&address, key).await;
            }
            (_, old_place, old) => {
                if place == KeyPlace::System {
                    // The secret names its address, so one that stays is never sent to another server.
                    self.clear_system().await.unwrap_or_default();
                }
                if old_place == KeyPlace::Memory {
                    *self.memory() = old;
                }
            }
        }
    }

    /// Forgets the key of the memory.
    pub(crate) fn forget(&self) {
        *self.memory() = None;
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
            (KeyPlace::System, Some(_)) => {
                let secret = self.patient(|vault| vault.read(), |_| Ok(())).await?;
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
        self.forget();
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
        self.patient(|vault| vault.delete(), |_| Ok(())).await
    }

    /// Waits for the system on a thread of its own, but not for ever. A work that did not begin in time never begins, and
    /// one that ends too late is undone before another one begins.
    async fn patient<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Vault) -> Result<T, NoVault> + Send + 'static,
        undo: impl FnOnce(&dyn Vault) -> Result<(), NoVault> + Send + 'static,
    ) -> Result<T, NoVault> {
        let vault = Arc::clone(self.vault.as_ref().ok_or(NoVault)?);
        let turn = Arc::clone(&self.turn);
        // The first of the two that sets it decides whether the work counts.
        let is_decided = Arc::new(AtomicBool::new(false));
        let decided = Arc::clone(&is_decided);
        let mut thread = tokio::task::spawn_blocking(move || {
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            if decided.load(Ordering::SeqCst) {
                return Err(NoVault);
            }
            let done = work(&*vault);
            if decided.swap(true, Ordering::SeqCst) {
                undo(&*vault)?;
                return Err(NoVault);
            }
            done
        });
        let ended = match tokio::time::timeout(self.patience, &mut thread).await {
            Ok(ended) => ended,
            Err(_) if is_decided.swap(true, Ordering::SeqCst) => thread.await,
            Err(_) => return Err(NoVault),
        };
        ended.unwrap_or(Err(NoVault))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Condvar;

    use super::*;

    const SHORT: Duration = Duration::from_millis(30);

    /// A storage of the system that writes only when its door is open.
    #[derive(Default)]
    struct Slow {
        secret: Mutex<Option<String>>,
        is_open: Mutex<bool>,
        door: Condvar,
    }

    impl Slow {
        fn open(&self) {
            *self.is_open.lock().expect("a door") = true;
            self.door.notify_all();
        }

        fn has(&self, key: &str) -> bool {
            let secret = self.secret.lock().expect("a secret");
            secret.as_ref().is_some_and(|secret| secret.contains(key))
        }
    }

    impl Vault for Slow {
        fn read(&self) -> Result<Option<String>, NoVault> {
            Ok(self.secret.lock().expect("a secret").clone())
        }

        fn write(&self, secret: &str) -> Result<(), NoVault> {
            let door = self.is_open.lock().expect("a door");
            drop(self.door.wait_while(door, |is_open| !*is_open));
            *self.secret.lock().expect("a secret") = Some(secret.to_owned());
            Ok(())
        }

        fn delete(&self) -> Result<(), NoVault> {
            *self.secret.lock().expect("a secret") = None;
            Ok(())
        }
    }

    fn address() -> ServerAddress {
        ServerAddress::read("https://api.example.com/v1").expect("an address")
    }

    fn key(text: &str) -> Key {
        Key::read(text).expect("a key")
    }

    #[tokio::test]
    async fn a_late_key_never_takes_the_place_of_a_newer_one() {
        let vault = Arc::new(Slow::default());
        let keys = Keys::stored_in(Arc::clone(&vault) as _);
        let hasty = keys.clone().waiting(SHORT);
        assert_eq!(
            hasty.keep(&address(), key("first-key")).await,
            KeyPlace::Memory
        );
        // This one did not begin in time, so it never begins.
        assert_eq!(hasty.clear_system().await, Err(NoVault));
        let address = address();
        let newer = keys.keep(&address, key("second-key"));
        let (place, ()) = tokio::join!(newer, async { vault.open() });
        assert_eq!(place, KeyPlace::System);
        assert!(vault.has("second-key"));
        assert!(!keys.remembers(&address));
    }

    #[tokio::test]
    async fn a_late_key_does_not_stay_in_the_system() {
        let vault = Arc::new(Slow::default());
        let keys = Keys::stored_in(Arc::clone(&vault) as _);
        let hasty = keys.clone().waiting(SHORT);
        assert_eq!(
            hasty.keep(&address(), key("late-key")).await,
            KeyPlace::Memory
        );
        vault.open();
        // The next work waits for the late one.
        assert_eq!(keys.clear_system().await, Ok(()));
        assert!(!vault.has("late-key"));
        assert!(keys.remembers(&address()));
    }

    #[tokio::test]
    async fn the_old_key_comes_back_to_its_place() {
        let vault = Arc::new(Slow::default());
        vault.open();
        let keys = Keys::stored_in(Arc::clone(&vault) as _);
        let old = || Some((address(), key("old-key")));
        for old_place in [KeyPlace::System, KeyPlace::Memory] {
            let place = keys.keep(&address(), key("new-key")).await;
            assert_eq!(place, KeyPlace::System);
            keys.put_back(place, old_place, old()).await;
            let back = keys.read(old_place, &address()).await.expect("an answer");
            assert_eq!(back.expect("a key").reveal(), "old-key");
            assert!(!vault.has("new-key"));
        }
        let place = keys.keep(&address(), key("new-key")).await;
        keys.put_back(place, KeyPlace::None, None).await;
        assert!(!vault.has("new-key") && !keys.remembers(&address()));
    }
}
