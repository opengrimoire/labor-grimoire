//! The notes and the contacts of an application, which are only for the person.

use lg_core::journal::{Contact, Journal, JournalChange};
use lg_store::Write;
use serde::Serialize;

use crate::session::{JobStep, Session, Step};
use crate::{App, AppError, Steps};

/// What the tab of the notes shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JournalView {
    /// Free text.
    pub notes: String,
    /// The people of the company.
    pub contacts: Vec<Contact>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

impl JournalView {
    fn of(session: &Session, journal: Journal) -> Self {
        Self {
            notes: journal.notes,
            contacts: journal.contacts,
            steps: session.steps(),
        }
    }
}

impl App {
    /// The notes and the contacts of an application.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, or if it cannot be read.
    pub async fn journal(&self, id: &str) -> Result<JournalView, AppError> {
        let session = self.session.lock().await;
        let saved = self.saved_job(id).await?;
        Ok(JournalView::of(&session, saved.journal))
    }

    /// Changes the notes or the contacts of an application. It is one step of undo. `writing` names the field where the
    /// person writes, as in [`App::change`].
    ///
    /// # Errors
    ///
    /// Fails if the job or the contact does not exist, something is over its limit, or it cannot be stored. Everything
    /// is then as before.
    pub async fn change_journal(
        &self,
        id: &str,
        change: JournalChange,
        writing: Option<&str>,
    ) -> Result<JournalView, AppError> {
        let mut session = self.session.lock().await;
        let mut saved = self.saved_job(id).await?;
        let next = saved.journal.changed(change)?;
        if next != saved.journal {
            self.store
                .write(&[Write::Journal(&saved.id, &next)])
                .await?;
            let last = std::mem::replace(&mut saved.journal, next);
            let step = JobStep::Journal(saved.id.clone(), last);
            session.remember(Step::jobs(vec![step]), writing);
        }
        Ok(JournalView::of(&session, saved.journal))
    }
}

#[cfg(test)]
mod tests {
    use lg_core::journal::ContactField;

    use super::*;
    use crate::Dossier;

    fn notes(text: &str) -> JournalChange {
        JournalChange::WriteNotes { text: text.into() }
    }

    #[tokio::test]
    async fn notes_and_contacts_have_undo_and_come_back_with_a_removed_job() {
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        let id = app.add_job("Cocinera\nPuebla").await.expect("a job");
        let id = id.view.row.id;
        for text in ["Pre", "Preguntar por el turno."] {
            app.change_journal(&id, notes(text), Some("notes"))
                .await
                .expect("a note");
        }
        let contact = "c1".to_owned();
        app.change_journal(
            &id,
            JournalChange::AddContact {
                id: contact.clone(),
            },
            None,
        )
        .await
        .expect("a contact");
        let change = JournalChange::WriteContact {
            id: contact,
            field: ContactField::Name,
            text: "Rosa Nieto".into(),
        };
        let written = app
            .change_journal(&id, change.clone(), None)
            .await
            .expect("a name");
        assert_eq!(written.contacts[0].name, "Rosa Nieto");

        app.remove_job(&id).await.expect("a removal");
        app.undo().await.expect("an undo");
        let back = app.journal(&id).await.expect("the notes");
        assert_eq!(
            (&back.notes, &back.contacts),
            (&written.notes, &written.contacts)
        );

        // The same words are no step, and all that was typed in one field is one.
        app.change_journal(&id, change, None)
            .await
            .expect("no change");
        for _ in 0..2 {
            let moved = app.undo().await.expect("an undo");
            assert_eq!(moved.applications, std::slice::from_ref(&id));
        }
        let first = app.journal(&id).await.expect("the notes");
        assert_eq!(first.notes, "Preguntar por el turno.");
        assert!(first.contacts.is_empty());
        app.undo().await.expect("an undo");
        assert_eq!(app.journal(&id).await.expect("the notes").notes, "");
    }
}
