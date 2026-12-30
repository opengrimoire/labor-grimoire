//! The only door to the product. The commands of the desktop app, the browser extension and the tests call the
//! same functions here.

mod about;
mod answers;
mod application;
mod browser;
mod company;
mod cv;
mod cv_file;
mod cv_view;
mod data;

mod extension;
mod failure;
mod file;
mod find;
mod folder;
mod help;
mod job;
mod journal;
mod keys;
mod letter;
mod link;
mod lock;
mod open;
mod prepare;
mod profile;
mod reader;
mod remote;
mod same_job;
mod sent;
mod server;
mod session;
mod table;
mod today;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use about::About;
pub use answers::{FormData, LibraryChange, LibraryView, Reply, SheetView, Target};
pub use application::{Happened, Remind, Rows};
pub use company::{CompanyOffer, LocalCompanies};
pub use cv::Cv;
pub use cv_file::{CvFile, CvText, FileKind, SavedCv};
pub use cv_view::{CvLine, CvView, Other, Thing, ThingKind};
pub use data::{BackupProblem, BackupView, Left};
pub use extension::{Browser, BrowserState, BrowserView, Computer, Connector, ExtensionView};
pub use failure::Failure;
pub use file::FileBytes;
pub use find::{CompanyRow, FindView, JobFilter, OpeningRow};
pub use help::{Help, HelpAsk, HelpMark, HelpProblem, HelpStep, NewTruth, Proposal, Spot};
use jiff::ZonedDateTime;
pub use job::{AddedJob, AskedView, JobRow, JobView, JobsView, NewAnswer, OtherJobs, Piece};
pub use journal::JournalView;
pub use keys::{KeyPlace, NoVault, SystemVault, Vault};
pub use letter::{
    FormAsks, LetterFact, LetterOffer, LetterView, PartFrom, PartView, ReadyLetter, Trouble,
};
pub use lg_core::change::{Change, ChangeError};
pub use lg_core::design::{Design, Paper};
pub use lg_core::dossier::Dossier;
pub use lg_core::journal::JournalChange;
pub use lg_core::language::Language;
pub use lg_core::letter::LetterChange;
pub use lg_core::profile::Id;
pub use lg_core::reminder::Interval;
use lg_document::DocumentError;
use lg_forms::answer::AnswerError;
use lg_forms::form::FormError;
pub use lg_host::{FoundJob, knock};
pub use lg_import::ImportError;
pub use lg_jobs::job::{JobChange, PostingError};
pub use lg_store::{SentAnswer, Setting, Settings, StoreError, Theme, WindowSize};
use lg_store::{Store, Write};
pub use link::{LinkProblem, LinkedJob};
use lock::Lock;
pub use open::Opener;
pub use prepare::{FilesView, Progress, ReadyFile};
pub use profile::{ProfileView, Received};
pub use reader::{READ_FILE, Reader, ReaderError, read_file};
pub use remote::{RemoteRow, RemoteSearch, RemoteView};
pub use sent::SentView;
use serde::{Deserialize, Serialize};
pub use server::{ModelView, NewServer, ServerInfo, ServerProblem, ServerStep, ServerView};
pub use session::{Moved, Steps};
pub use table::TableFile;
use thiserror::Error;
pub use today::{TodayView, Waiting};
use tokio::sync::{Mutex, Notify, watch};

use crate::data::{ChosenBackup, forget_chosen};
use crate::link::Web;
use crate::prepare::{Documents, Finished};
use crate::remote::Answers;
use crate::server::Servers;
use crate::session::Session;

/// Name of the database in the folder of the app.
const DATABASE: &str = "labor.sqlite";

/// Why the app could not do something.
#[derive(Debug, Error)]
pub enum AppError {
    /// The folder of the data cannot be created or closed to other users.
    #[error("the folder {0} cannot be used: {1}")]
    Folder(PathBuf, io::Error),
    /// Another app uses the folder now, and only one may write the profile.
    #[error("the app is already open")]
    AlreadyOpen,
    /// The data cannot be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The profile cannot change in this way.
    #[error(transparent)]
    Change(#[from] ChangeError),
    /// A file cannot be read.
    #[error(transparent)]
    Reader(#[from] ReaderError),
    /// A text cannot be a posting.
    #[error(transparent)]
    Posting(#[from] PostingError),
    /// A link gives no job.
    #[error(transparent)]
    Link(#[from] LinkProblem),
    /// A model cannot help.
    #[error(transparent)]
    Help(#[from] HelpProblem),
    /// A server of a model does not help.
    #[error(transparent)]
    Server(#[from] ServerProblem),
    /// A backup cannot be written or used.
    #[error(transparent)]
    Backup(#[from] BackupProblem),
    /// A job does not exist, or not any more.
    #[error("there is no job `{0}`")]
    NoJob(Id),
    /// The person does not follow a company, or it does not exist.
    #[error("there is no company `{0}`")]
    NoCompany(String),
    /// The person follows too many companies.
    #[error("the person follows too many companies")]
    TooManyCompanies,
    /// An answer cannot be kept.
    #[error(transparent)]
    Answer(#[from] AnswerError),
    /// The questions of a form cannot be read.
    #[error(transparent)]
    Form(#[from] FormError),
    /// A document cannot be made.
    #[error(transparent)]
    Document(#[from] DocumentError),
    /// A file of the person cannot be written.
    #[error("the file cannot be written: {0}")]
    Save(io::Error),
    /// The system cannot show a folder or an address.
    #[error("the system cannot open it: {0}")]
    Open(io::Error),
    /// The system gives no random numbers.
    #[error("there are no random numbers: {0}")]
    Random(io::Error),
}

/// Why nothing of this session is kept. The interface has a text for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotKept {
    /// A newer version of the app wrote the data.
    Newer,
    /// The data cannot be understood.
    Damaged,
    /// The disk has no space.
    Full,
    /// The folder or the file cannot be used.
    Folder,
}

impl From<&AppError> for NotKept {
    fn from(error: &AppError) -> Self {
        match error {
            AppError::Store(StoreError::Newer) => Self::Newer,
            AppError::Store(StoreError::Damaged(_)) => Self::Damaged,
            AppError::Store(StoreError::Full) => Self::Full,
            AppError::Store(StoreError::Database(_))
            | AppError::AlreadyOpen
            | AppError::Folder(..)
            | AppError::Change(_)
            | AppError::Reader(_)
            | AppError::Posting(_)
            | AppError::Link(_)
            | AppError::Help(_)
            | AppError::Server(_)
            | AppError::Backup(_)
            | AppError::NoJob(_)
            | AppError::NoCompany(_)
            | AppError::TooManyCompanies
            | AppError::Answer(_)
            | AppError::Form(_)
            | AppError::Document(_)
            | AppError::Save(_)
            | AppError::Open(_)
            | AppError::Random(_) => Self::Folder,
        }
    }
}

/// A name that nothing else has, also after an undo. The letter tells what it names.
fn new_id(letter: char) -> Result<Id, AppError> {
    let number = getrandom::u64().map_err(|error| AppError::Random(error.into()))?;
    Ok(format!("{letter}{number:016x}"))
}

/// The choices that the interface shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Preferences {
    theme: Theme,
    language: Option<Language>,
    design: Design,
    paper: Option<Paper>,
    interval: Interval,
    help: bool,
    not_kept: Option<NotKept>,
}

/// The open app: one folder with the data of one person.
#[derive(Clone, Debug)]
pub struct App {
    store: Store,
    session: Arc<Mutex<Session>>,
    not_kept: Option<NotKept>,
    reader: Arc<Reader>,
    documents: Arc<Documents>,
    /// Who writes or reads the files of the documents. A copy of what was sent never has files of two moments. Who needs
    /// the session too takes this one first.
    folder: Arc<Mutex<()>>,
    /// Shows folders and addresses. Only the desktop app has one that does it.
    opener: Arc<Opener>,
    /// The sites of the web. Only the desktop app has the real ones.
    web: Web,
    /// The server of a model that the person chose. Only the desktop app can ask one.
    servers: Servers,
    /// What the open board answered in the last hour.
    answers: Answers,
    /// Connects the browsers. Only the desktop app and the tests of it have one.
    connector: Option<Arc<Connector>>,
    /// The backup that waits for a yes of the person.
    chosen_backup: Arc<Mutex<Option<ChosenBackup>>>,
    /// Something can wait for the work in the background.
    wake: Arc<Notify>,
    /// What changed without the interface, one after another.
    finished: Arc<watch::Sender<Vec<Finished>>>,
    /// A moment that never passes, for tests and invented data. Without it the clock of the system counts.
    moment: Option<ZonedDateTime>,
    /// It is free again when the last copy of the app is gone.
    _lock: Option<Arc<Lock>>,
}

impl App {
    /// Opens the data in a folder. It creates what is missing, and only this user of the system can read it.
    ///
    /// # Errors
    ///
    /// Fails if the folder or the database cannot be used, or if another app uses it now. The data then stays as it was.
    pub async fn open(folder: &Path) -> Result<Self, AppError> {
        let lock = folder::create_private(folder)
            .and_then(|()| lock::lock(folder))
            .map_err(|error| AppError::Folder(folder.to_owned(), error))?
            .ok_or(AppError::AlreadyOpen)?;
        if let Err(error) = forget_chosen(folder) {
            eprintln!("An old copy of a backup stays: {error}");
        }
        let store = Store::open(&folder.join(DATABASE)).await?;
        Self::with(store, Documents::kept(folder), None, Some(lock)).await
    }

    /// Opens an app that forgets everything at its end, and says why.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory or no folder for its files.
    pub async fn temporary(reason: Option<NotKept>) -> Result<Self, AppError> {
        let store = Store::temporary().await?;
        Self::with(store, Documents::temporary()?, reason, None).await
    }

    /// Opens an app that forgets everything and starts with an invented person, for tests and for the interface in a
    /// browser.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory or no folder for its files.
    pub async fn sample(dossier: &Dossier, reason: Option<NotKept>) -> Result<Self, AppError> {
        let store = Store::temporary().await?;
        store.write(&[Write::Dossier(dossier)]).await?;
        Self::with(store, Documents::temporary()?, reason, None).await
    }

    async fn with(
        store: Store,
        documents: Documents,
        not_kept: Option<NotKept>,
        lock: Option<Lock>,
    ) -> Result<Self, AppError> {
        let settings = store.settings().await?;
        let dossier = store.dossier().await?;
        let library = store.library().await?;
        let mut session = Session::new(dossier, library, settings.interval);
        session.helps.turn(settings.help);
        Ok(Self {
            store,
            session: Arc::new(Mutex::new(session)),
            not_kept,
            reader: Arc::new(Reader::of_this_program()),
            documents: Arc::new(documents),
            folder: Arc::default(),
            opener: Arc::new(Opener::none()),
            web: Web::none(),
            servers: Servers::none(),
            answers: Answers::default(),
            connector: None,
            chosen_backup: Arc::default(),
            wake: Arc::default(),
            finished: Arc::new(watch::Sender::new(Vec::new())),
            moment: None,
            _lock: lock.map(Arc::new),
        })
    }

    /// Reads files with another program. Without it, the app starts itself with [`READ_FILE`].
    #[must_use]
    pub fn reading_with(self, reader: Reader) -> Self {
        Self {
            reader: Arc::new(reader),
            ..self
        }
    }

    /// Shows folders and addresses in this way. Without it, the app opens nothing.
    #[must_use]
    pub fn opening_with(self, opener: Opener) -> Self {
        Self {
            opener: Arc::new(opener),
            ..self
        }
    }

    /// Stops the clock at a moment, so invented data is the same on each day.
    #[must_use]
    pub fn at(self, moment: ZonedDateTime) -> Self {
        Self {
            moment: Some(moment),
            ..self
        }
    }

    fn now(&self) -> ZonedDateTime {
        self.moment.clone().unwrap_or_else(ZonedDateTime::now)
    }

    /// Why the data is gone after the app closes, or nothing when it is kept.
    #[must_use]
    pub fn not_kept(&self) -> Option<NotKept> {
        self.not_kept
    }

    /// Reads the choices of the user.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn settings(&self) -> Result<Settings, AppError> {
        Ok(self.store.settings().await?)
    }

    /// Reads what the interface shows of the choices.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn preferences(&self) -> Result<Preferences, AppError> {
        let settings = self.settings().await?;
        Ok(Preferences {
            theme: settings.theme,
            language: settings.language,
            design: settings.design,
            paper: settings.paper,
            interval: settings.interval,
            help: settings.help,
            not_kept: self.not_kept,
        })
    }

    /// Stores one choice of the user.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_setting(&self, setting: Setting) -> Result<(), AppError> {
        match setting {
            Setting::Interval(interval) => {
                let mut session = self.session.lock().await;
                self.store.save_setting(setting).await?;
                session.interval = interval;
            }
            Setting::Help(is_on) => {
                // Without a place on the disk, the choice is good until the app closes.
                self.session.lock().await.helps.turn(is_on);
                self.store.save_setting(setting).await?;
            }
            _ => self.store.save_setting(setting).await?,
        }
        Ok(())
    }
}
