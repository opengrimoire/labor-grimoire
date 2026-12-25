//! Everything that a step of the person stores.

use lg_core::dossier::Dossier;
use lg_core::life::Life;
use lg_core::profile::Id;

use crate::copy::{Copy, write_copy};
use crate::dossier::write_dossier;
use crate::job::{SavedJob, delete_job, write_job, write_life};
use crate::{Store, StoreError};

/// One thing to store.
#[derive(Clone, Copy, Debug)]
pub enum Write<'a> {
    /// The profile in place of the last one.
    Dossier(&'a Dossier),
    /// A job, new or changed. The posting and the application of a job that is already there stay as they are.
    Job(&'a SavedJob),
    /// Where the application to a job is now.
    Life(&'a Id, &'a Life),
    /// A copy of what was sent. It has a name that no other copy has.
    Copy(&'a Copy),
    /// Deletes a job with its posting and its application. Without the job nothing happens.
    NoJob(&'a Id),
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
                Write::Job(saved) => write_job(&mut transaction, saved).await?,
                Write::Life(id, life) => write_life(&mut transaction, id, life).await?,
                Write::Copy(copy) => write_copy(&mut transaction, copy).await?,
                Write::NoJob(id) => delete_job(&mut transaction, id).await?,
            }
        }
        transaction.commit().await?;
        Ok(())
    }
}
