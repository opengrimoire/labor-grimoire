//! The server of a model that the person chose, and the way to send it a request.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as Now, PoisonError};

use lg_sources::net::model::{
    Dialect, Key, Model, ModelError, Models, NoModels, Server, ServerAddress,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::{Mutex, oneshot};

use crate::keys::{Keys, NoVault};
use crate::{App, AppError, HelpProblem, KeyPlace, Proposal, Vault};

/// Why a server of a model does not help.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum ServerProblem {
    /// The person chose no server, or another one than the window says.
    #[error("there is no such server")]
    NoServer,
    /// The person chose no model, another one than the window says, or one that the server does not have.
    #[error("there is no such model")]
    NoModel,
    /// The key is not on this device any more.
    #[error("the key is gone")]
    KeyGone,
    /// The storage of the system does not give the key.
    #[error("the system does not give the key")]
    KeyLocked,
    /// The person stopped it.
    #[error("the person stopped it")]
    Stopped,
    /// The model answered without reading everything.
    #[error("the model did not read everything")]
    QuestionCut,
    /// The server gives no answer.
    #[error(transparent)]
    #[serde(untagged)]
    Model(#[from] ModelError),
}

impl From<ModelError> for AppError {
    fn from(error: ModelError) -> Self {
        Self::Server(error.into())
    }
}

/// What the person types to connect a server. It has no `Debug`, because it has the key.
#[derive(Clone, Deserialize)]
pub struct NewServer {
    /// How it wants its questions.
    pub dialect: Dialect,
    /// Where it is.
    pub address: String,
    /// The key, or nothing for a server that needs none.
    pub key: String,
}

/// The server, as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ServerInfo {
    /// How it wants its questions.
    pub dialect: Dialect,
    /// Its whole address.
    pub address: String,
    /// The name that tells who gets the text.
    pub host: String,
    /// Where its key is.
    pub key: KeyPlace,
}

/// How far the person came with a server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ServerView {
    /// There is none. Copy and paste works.
    None,
    /// It answers, but the person did not choose a model.
    NoModel {
        /// The server.
        server: ServerInfo,
    },
    /// It can get requests.
    Ready {
        /// The server.
        server: ServerInfo,
        /// The model.
        model: ModelView,
    },
    /// The key was only in the memory, or the data comes from another device.
    KeyMissing {
        /// The server.
        server: ServerInfo,
    },
}

/// A model that the person can choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ModelView {
    /// The name for the server.
    pub id: String,
    /// The name for a person.
    pub name: String,
}

/// The server after a change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ServerStep {
    /// The server now.
    pub server: ServerView,
    /// The system did not delete the key before, so it can still be there.
    pub is_key_left: bool,
}

/// The server, as the database has it. It never has the key.
#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    dialect: Dialect,
    address: String,
    key: KeyPlace,
    model: Option<Model>,
}

struct Chosen {
    dialect: Dialect,
    address: ServerAddress,
    key: KeyPlace,
    model: Option<Model>,
}

impl Chosen {
    /// Data of a backup is as unknown as what a person types.
    fn read(stored: Stored) -> Option<Self> {
        Some(Self {
            dialect: stored.dialect,
            address: ServerAddress::read(&stored.address).ok()?,
            key: stored.key,
            model: stored.model.filter(Model::is_usable),
        })
    }

    fn stored(&self) -> Stored {
        Stored {
            dialect: self.dialect,
            address: self.address.as_str().to_owned(),
            key: self.key,
            model: self.model.clone(),
        }
    }
}

/// The models of the last server that answered.
type Listed = Option<(ServerAddress, Vec<Model>)>;

/// The server and what belongs to it.
#[derive(Clone)]
pub(crate) struct Servers {
    models: Arc<dyn Models>,
    keys: Keys,
    /// Who changes the server. The row and the key then always belong together.
    turn: Arc<Mutex<()>>,
    /// How many times a server came or went, so a slow connection does not undo what the person did meanwhile.
    changes: Arc<AtomicU64>,
    listed: Arc<Now<Listed>>,
}

impl Servers {
    /// No server can be asked, and keys stay in the memory.
    pub(crate) fn none() -> Self {
        Self {
            models: Arc::new(NoModels),
            keys: Keys::default(),
            turn: Arc::default(),
            changes: Arc::default(),
            listed: Arc::default(),
        }
    }

    fn list(&self, address: &ServerAddress) -> Option<Vec<Model>> {
        let listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        let own = listed.as_ref().filter(|(owner, _)| owner == address);
        own.map(|(_, models)| models.clone())
    }

    fn set_list(&self, listed: Listed) {
        *self.listed.lock().unwrap_or_else(PoisonError::into_inner) = listed;
    }

    fn view(&self, chosen: Option<Chosen>) -> ServerView {
        let Some(chosen) = chosen else {
            return ServerView::None;
        };
        let server = ServerInfo {
            dialect: chosen.dialect,
            address: chosen.address.as_str().to_owned(),
            host: chosen.address.host(),
            key: chosen.key,
        };
        if chosen.key == KeyPlace::Memory && !self.keys.remembers(&chosen.address) {
            return ServerView::KeyMissing { server };
        }
        match chosen.model {
            Some(Model { id, name, .. }) => ServerView::Ready {
                server,
                model: ModelView { id, name },
            },
            None => ServerView::NoModel { server },
        }
    }
}

impl fmt::Debug for Servers {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Servers")
    }
}

impl App {
    /// Asks the servers of models in this way. Without it, the app asks none.
    #[must_use]
    pub fn asking_models(self, models: Arc<dyn Models>) -> Self {
        let servers = Servers {
            models,
            ..self.servers
        };
        Self { servers, ..self }
    }

    /// Stores the key of a server here. Without it, a key is gone when the app closes.
    #[must_use]
    pub fn storing_keys_in(self, vault: Arc<dyn Vault>) -> Self {
        let servers = Servers {
            keys: Keys::stored_in(vault),
            ..self.servers
        };
        Self { servers, ..self }
    }

    async fn chosen(&self) -> Result<Option<Chosen>, AppError> {
        let stored = self.store.server::<Stored>().await?;
        Ok(stored.and_then(Chosen::read))
    }

    /// The server of the person. It does not ask the server or the storage of the system.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn server(&self) -> Result<ServerView, AppError> {
        Ok(self.servers.view(self.chosen().await?))
    }

    /// Connects a server in the place of the one before it, when it says which models it has. Without a new key, the same
    /// server keeps the key that it has.
    ///
    /// # Errors
    ///
    /// Fails if the help is off, if the server gives no list, if another change came meanwhile, or if the database cannot
    /// be written. The server before it then stays, with its key.
    pub async fn connect_server(&self, new: NewServer) -> Result<ServerStep, AppError> {
        self.is_helping().await?;
        let address = ServerAddress::read(&new.address)?;
        let typed = match new.key.trim() {
            "" => None,
            key => Some(Key::read(key)?),
        };
        let changes = self.servers.changes.load(Ordering::SeqCst);
        let is_same = |chosen: &Chosen| chosen.address == address && chosen.dialect == new.dialect;
        let kept = match typed {
            Some(_) => None,
            None => self.chosen().await?.filter(is_same),
        };
        let is_kept = kept.is_some();
        let server = match kept {
            Some(chosen) => self.with_key(chosen).await?.0,
            None => Server {
                dialect: new.dialect,
                address: address.clone(),
                key: typed,
            },
        };
        let models = self.servers.models.list(&server).await?;

        let _turn = self.servers.turn.lock().await;
        self.is_helping().await?;
        if self.servers.changes.load(Ordering::SeqCst) != changes {
            return Err(ServerProblem::Stopped.into());
        }
        let before = self.chosen().await?;
        // With only a new key, the model stays.
        let model = before
            .as_ref()
            .filter(|before| is_same(before))
            .and_then(|before| before.model.clone())
            .filter(|model| models.iter().any(|other| other.id == model.id));
        let old_place = before.as_ref().map_or(KeyPlace::None, |before| before.key);
        let keys = &self.servers.keys;
        let mut old = None;
        let place = match server.key {
            _ if is_kept => old_place,
            Some(key) => {
                if let Some(Chosen { key, address, .. }) = before {
                    // A key that the system does not give cannot come back, and the person has a new one.
                    let read = keys.read(key, &address).await.unwrap_or_default();
                    old = read.map(|key| (address, key));
                }
                keys.keep(&address, key).await
            }
            None => KeyPlace::None,
        };
        let chosen = Chosen {
            dialect: server.dialect,
            address,
            key: place,
            model,
        };
        if let Err(problem) = self.store.save_server(Some(&chosen.stored())).await {
            if !is_kept {
                keys.put_back(place, old_place, old).await;
            }
            return Err(problem.into());
        }
        self.servers.changes.fetch_add(1, Ordering::SeqCst);
        // A key in the system took the place of the one before it.
        let is_key_left = old_place == KeyPlace::System
            && place != KeyPlace::System
            && keys.clear_system().await.is_err();
        if place == KeyPlace::None {
            keys.forget();
        }
        self.servers
            .set_list(Some((chosen.address.clone(), models)));
        self.session.lock().await.helps.stop_all();
        Ok(ServerStep {
            server: self.servers.view(Some(chosen)),
            is_key_left,
        })
    }

    /// The models of the server. It asks the server only if it did not answer since the app is open.
    ///
    /// # Errors
    ///
    /// Fails if the help is off, if there is no server, or if it gives no list.
    pub async fn server_models(&self) -> Result<Vec<ModelView>, AppError> {
        self.is_helping().await?;
        let chosen = self.chosen().await?.ok_or(ServerProblem::NoServer)?;
        let models = match self.servers.list(&chosen.address) {
            Some(models) => models,
            None => {
                let (server, _) = self.with_key(chosen).await?;
                let models = self.servers.models.list(&server).await?;
                self.servers
                    .set_list(Some((server.address, models.clone())));
                models
            }
        };
        let views = models.into_iter();
        Ok(views
            .map(|Model { id, name, .. }| ModelView { id, name })
            .collect())
    }

    /// Chooses a model of the last list.
    ///
    /// # Errors
    ///
    /// Fails if the server does not have it, or if the database cannot be written.
    pub async fn choose_model(&self, id: &str) -> Result<ServerView, AppError> {
        let _turn = self.servers.turn.lock().await;
        let mut chosen = self.chosen().await?.ok_or(ServerProblem::NoServer)?;
        let models = self.servers.list(&chosen.address).unwrap_or_default();
        let model = models.into_iter().find(|model| model.id == id);
        chosen.model = Some(model.ok_or(ServerProblem::NoModel)?);
        self.store.save_server(Some(&chosen.stored())).await?;
        Ok(self.servers.view(Some(chosen)))
    }

    /// Forgets the server and its key, and stops what it is doing.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn disconnect_server(&self) -> Result<ServerStep, AppError> {
        let (is_key_left, ()) = self
            .leaving_server(async { Ok(self.store.save_server::<Stored>(None).await?) })
            .await?;
        Ok(ServerStep {
            server: ServerView::None,
            is_key_left,
        })
    }

    /// Does a work that also deletes the row of the server, and then forgets the key. Returns whether the key can still
    /// be there. When the work fails, the key stays.
    pub(crate) async fn leaving_server<T>(
        &self,
        work: impl Future<Output = Result<T, AppError>>,
    ) -> Result<(bool, T), AppError> {
        let _turn = self.servers.turn.lock().await;
        let before = self.chosen().await?;
        let done = work.await?;
        self.servers.changes.fetch_add(1, Ordering::SeqCst);
        self.servers.set_list(None);
        self.session.lock().await.helps.stop_all();
        let place = before.map_or(KeyPlace::None, |before| before.key);
        Ok((self.servers.keys.delete(place).await.is_err(), done))
    }

    /// Sends the text of a request, exactly as [`App::ask_help`] gave it, and reads the answer. Everything else goes on
    /// meanwhile. The address and the model are the ones that the person read before.
    ///
    /// # Errors
    ///
    /// Fails if the request is gone, if the server does not help, if the person stops it, or if the answer cannot be
    /// read. The request then stays, so the person can copy it or send it again.
    pub async fn send_help(
        &self,
        id: &str,
        address: &str,
        model: &str,
    ) -> Result<Vec<Proposal>, AppError> {
        let (text, mut stopped) = self.session.lock().await.helps.send(id)?;
        let said = tokio::select! {
            // A stop also ends the connection, because it drops the work.
            _ = &mut stopped => Err(ServerProblem::Stopped.into()),
            said = self.ask_server(&text, address, model) => said,
        };
        {
            let mut session = self.session.lock().await;
            if !matches!(stopped.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
                return Err(ServerProblem::Stopped.into());
            }
            session.helps.stop(id);
        }
        let said = said?;
        match self.read_help(id, &said.text).await {
            Err(AppError::Help(problem)) if said.is_question_cut && problem.is_unread() => {
                Err(ServerProblem::QuestionCut.into())
            }
            read => read,
        }
    }

    /// Stops the sending of a request. The request stays.
    pub async fn stop_help(&self, id: &str) {
        self.session.lock().await.helps.stop(id);
    }

    async fn ask_server(
        &self,
        text: &str,
        address: &str,
        model: &str,
    ) -> Result<lg_sources::net::model::Said, AppError> {
        let chosen = self.chosen().await?;
        let chosen = chosen.filter(|chosen| chosen.address.as_str() == address);
        let chosen = chosen.ok_or(ServerProblem::NoServer)?;
        let (server, chosen) = self.with_key(chosen).await?;
        let chosen = chosen
            .filter(|chosen| chosen.id == model)
            .ok_or(ServerProblem::NoModel)?;
        Ok(self.servers.models.ask(&server, &chosen, text).await?)
    }

    async fn with_key(&self, chosen: Chosen) -> Result<(Server, Option<Model>), AppError> {
        let key = self.servers.keys.read(chosen.key, &chosen.address).await;
        let key = key.map_err(|NoVault| ServerProblem::KeyLocked)?;
        if key.is_none() && chosen.key != KeyPlace::None {
            return Err(ServerProblem::KeyGone.into());
        }
        let server = Server {
            dialect: chosen.dialect,
            address: chosen.address,
            key,
        };
        Ok((server, chosen.model))
    }

    async fn is_helping(&self) -> Result<(), HelpProblem> {
        let session = self.session.lock().await;
        session.helps.is_on().then_some(()).ok_or(HelpProblem::Off)
    }
}

#[cfg(test)]
pub(crate) mod tests;
