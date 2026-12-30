//! What the interface learns when something fails: a kind that it has a text for, and not the words of a library.

use lg_core::change::ChangeError;
use lg_forms::answer::AnswerError;
use lg_forms::form::FormError;
use lg_import::ImportError;
use lg_jobs::job::PostingError;
use serde::Serialize;
use thiserror::Error;

use crate::{
    AppError, BackupProblem, HelpProblem, LinkProblem, NotKept, ReaderError, ServerProblem,
};

/// Why the app did not do what the interface asked. The profile is then as before.
#[derive(Clone, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Failure {
    /// The data cannot be read or stored.
    #[error("the data cannot be read or stored: {0:?}")]
    NotKept(NotKept),
    /// A text has too many letters.
    #[error("a text is too long")]
    TooLong,
    /// The profile has too many things.
    #[error("the profile has too many things")]
    TooMany,
    /// The change does not fit the profile. The interface should not have asked for it.
    #[error("the change does not fit the profile: {0}")]
    Refused(String),
    /// A file cannot be read, and the file is the reason.
    #[error("the file cannot be read: {0}")]
    File(ImportError),
    /// The program that reads files does not start.
    #[error("the reader does not start: {0}")]
    Reader(String),
    /// A text cannot be a posting.
    #[error("the posting cannot be saved: {0}")]
    Posting(PostingError),
    /// A link gives no job.
    #[error("the link gives no job: {0}")]
    Link(LinkProblem),
    /// A model cannot help.
    #[error("a model cannot help: {0}")]
    Help(HelpProblem),
    /// A server of a model does not help.
    #[error("a server cannot help: {0}")]
    Server(ServerProblem),
    /// A backup cannot be written or used.
    #[error("the backup does not work: {0}")]
    Backup(BackupProblem),
    /// A document cannot be made.
    #[error("the document cannot be made")]
    Document,
    /// A file of the person cannot be written, for example because the disk is full.
    #[error("the file cannot be saved")]
    Save,
    /// The system cannot show a folder or an address.
    #[error("the system cannot open it")]
    Open,
    /// A job does not exist, or not any more.
    #[error("the job does not exist")]
    NoJob,
    /// The person does not follow the company, or it does not exist.
    #[error("the company does not exist")]
    NoCompany,
    /// The person follows too many companies.
    #[error("the person follows too many companies")]
    TooManyCompanies,
}

impl From<AppError> for Failure {
    fn from(error: AppError) -> Self {
        match error {
            AppError::Store(_) | AppError::AlreadyOpen | AppError::Folder(..) => {
                Self::NotKept(NotKept::from(&error))
            }
            AppError::Change(ChangeError::TooLong) | AppError::Answer(AnswerError::TooLong) => {
                Self::TooLong
            }
            AppError::Change(ChangeError::TooMany)
            | AppError::Answer(AnswerError::TooMany)
            | AppError::Form(FormError::TooMany) => Self::TooMany,
            AppError::Answer(
                error @ (AnswerError::Empty | AnswerError::Unfit | AnswerError::Yours),
            ) => Self::Refused(error.to_string()),
            AppError::Form(error @ FormError::Unreadable) => Self::Refused(error.to_string()),
            AppError::Change(
                error @ (ChangeError::Unknown(_)
                | ChangeError::Name(_)
                | ChangeError::Empty
                | ChangeError::Unfit),
            ) => Self::Refused(error.to_string()),
            AppError::Reader(ReaderError::File(error)) => Self::File(error),
            AppError::Reader(ReaderError::Start(error)) => Self::Reader(error.to_string()),
            AppError::Posting(error) => Self::Posting(error),
            AppError::Link(problem) => Self::Link(problem),
            AppError::Help(problem) => Self::Help(problem),
            AppError::Server(problem) => Self::Server(problem),
            AppError::Backup(problem) => Self::Backup(problem),
            AppError::NoJob(_) => Self::NoJob,
            AppError::NoCompany(_) => Self::NoCompany,
            AppError::TooManyCompanies => Self::TooManyCompanies,
            AppError::Document(_) => Self::Document,
            AppError::Save(_) => Self::Save,
            AppError::Open(_) => Self::Open,
            AppError::Random(_) => Self::Refused(error.to_string()),
        }
    }
}
