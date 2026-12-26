//! Everything that a step of the person stores.

use lg_core::dossier::Dossier;
use lg_core::journal::Journal;
use lg_core::letter::Letter;
use lg_core::life::Life;
use lg_core::opening::{Company, Followed};
use lg_core::profile::Id;
use lg_core::reminder::Reminder;
use lg_forms::answer::Library;
use lg_forms::form::Form;

use crate::company::{delete_company, write_company, write_followed};
use crate::copy::{Copy, write_copy};
use crate::dossier::write_dossier;
use crate::job::{
    Files, SavedJob, delete_job, write_files, write_form, write_job, write_journal, write_letter,
    write_life, write_reminder,
};
use crate::library::write_library;
use crate::{Store, StoreError};

/// One thing to store.
#[derive(Clone, Copy, Debug)]
pub enum Write<'a> {
    /// The profile in place of the last one.
    Dossier(&'a Dossier),
    /// The answers that the person gave to forms, in place of the last ones.
    Library(&'a Library),
    /// A job, new or changed. The posting and the application of a job that is already there stay as they are.
    Job(&'a SavedJob),
    /// Where the application to a job is now.
    Life(&'a Id, &'a Life),
    /// The form of the application to a job.
    Form(&'a Id, &'a Form),
    /// The files of the application to a job.
    Files(&'a Id, &'a Files),
    /// The letter of the application to a job.
    Letter(&'a Id, &'a Letter),
    /// When the app reminds the person of the application to a job.
    Reminder(&'a Id, Reminder),
    /// The notes and the contacts of the application to a job.
    Journal(&'a Id, &'a Journal),
    /// A copy of what was sent. It has a name that no other copy has.
    Copy(&'a Copy),
    /// Deletes a job with its posting and its application. Without the job nothing happens.
    NoJob(&'a Id),
    /// A company that the person follows. Its jobs stay as they are.
    Company(&'a Company),
    /// A company that the person follows with its jobs, in place of the last ones.
    Followed(&'a Followed),
    /// Deletes a company with its jobs. Without the company nothing happens.
    NoCompany(&'a str),
}

impl Store {
    /// Stores several things together. When one of them fails, all stay as they were.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn write(&self, writes: &[Write<'_>]) -> Result<(), StoreError> {
        let mut transaction = self.writer.begin().await?;
        for write in writes {
            match write {
                Write::Dossier(dossier) => write_dossier(&mut transaction, dossier).await?,
                Write::Library(library) => write_library(&mut transaction, library).await?,
                Write::Job(saved) => write_job(&mut transaction, saved).await?,
                Write::Life(id, life) => write_life(&mut transaction, id, life).await?,
                Write::Form(id, form) => write_form(&mut transaction, id, form).await?,
                Write::Files(id, files) => write_files(&mut transaction, id, files).await?,
                Write::Letter(id, letter) => write_letter(&mut transaction, id, letter).await?,
                Write::Reminder(id, reminder) => {
                    write_reminder(&mut transaction, id, *reminder).await?;
                }
                Write::Journal(id, journal) => {
                    write_journal(&mut transaction, id, journal).await?;
                }
                Write::Copy(copy) => write_copy(&mut transaction, copy).await?,
                Write::NoJob(id) => delete_job(&mut transaction, id).await?,
                Write::Company(company) => write_company(&mut transaction, company).await?,
                Write::Followed(followed) => write_followed(&mut transaction, followed).await?,
                Write::NoCompany(board) => delete_company(&mut transaction, board).await?,
            }
        }
        transaction.commit().await?;
        Ok(())
    }
}
