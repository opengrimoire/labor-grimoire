//! The profile while the app is open: each change is stored at once, and can be undone until the app closes.

use std::io;
use std::sync::Arc;

use lg_core::change::Change;
use lg_core::dossier::Dossier;
use lg_core::language::Language;
use lg_core::notes::Note;
use lg_core::profile::Id;
use lg_import::json_resume;
use serde::Serialize;

use crate::{App, AppError, ReaderError};

/// The most steps that can be undone.
const MOST_STEPS: usize = 100;

/// The profile now, before each step, and after each step that was undone.
#[derive(Debug, Default)]
pub(crate) struct Session {
    now: Arc<Dossier>,
    before: Vec<Arc<Dossier>>,
    after: Vec<Arc<Dossier>>,
    /// The field that the last step wrote in, while the person still writes there.
    writing: Option<String>,
}

impl Session {
    pub(crate) fn new(dossier: Dossier) -> Self {
        Self {
            now: Arc::new(dossier),
            ..Self::default()
        }
    }

    fn view(&self) -> ProfileView {
        ProfileView {
            order: self
                .now
                .profile
                .newest_first()
                .into_iter()
                .map(|entry| entry.id.clone())
                .collect(),
            notes: self.now.profile.notes(),
            dossier: Arc::clone(&self.now),
            can_undo: !self.before.is_empty(),
            can_redo: !self.after.is_empty(),
        }
    }

    fn step(&mut self, next: Arc<Dossier>, writing: Option<&str>) {
        let last = std::mem::replace(&mut self.now, next);
        let goes_on = writing.is_some() && self.writing.as_deref() == writing;
        if !goes_on {
            self.before.push(last);
            if self.before.len() > MOST_STEPS {
                self.before.remove(0);
            }
        }
        self.after.clear();
        self.writing = writing.map(str::to_owned);
    }
}

/// The profile as the interface shows it.
#[derive(Clone, Debug, Serialize)]
pub struct ProfileView {
    /// The profile and its open reviews.
    pub dossier: Arc<Dossier>,
    /// The entries in the order that a document has them.
    pub order: Vec<Id>,
    /// What the margin of the profile says.
    pub notes: Vec<Note>,
    /// A step can be undone.
    pub can_undo: bool,
    /// A step that was undone can come back.
    pub can_redo: bool,
}

/// What a file did to the profile.
#[derive(Clone, Debug, Serialize)]
pub struct Received {
    /// The profile with its drafts.
    pub view: ProfileView,
    /// The review that waits for the person, or nothing if the profile already had everything.
    pub review: Option<Id>,
}

/// A name that no other review has, also after an undo.
fn new_review_id() -> Result<Id, ReaderError> {
    let number = getrandom::u64().map_err(io::Error::from)?;
    Ok(format!("r{number:016x}"))
}

impl App {
    /// The profile now.
    pub async fn profile(&self) -> ProfileView {
        self.session.lock().await.view()
    }

    /// Changes the profile and stores it. All changes happen or none, and they are one step of undo. `writing` names
    /// the field where the person writes. Changes with the same name, one after the other, are one step together.
    ///
    /// # Errors
    ///
    /// Fails if a change is not possible or the profile cannot be stored. The profile is then as before.
    pub async fn change(
        &self,
        changes: &[Change],
        writing: Option<&str>,
    ) -> Result<ProfileView, AppError> {
        let mut session = self.session.lock().await;
        let next = session.now.changed(changes)?;
        if next != *session.now {
            self.store.save_dossier(&next).await?;
            session.step(Arc::new(next), writing);
        }
        Ok(session.view())
    }

    /// Reads a file, or a pasted text, and puts what is new in the profile as drafts. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or the profile cannot be stored. The profile is then as before.
    pub async fn receive(&self, name: &str, bytes: &[u8]) -> Result<Received, AppError> {
        // The person can go on writing while the file is read.
        let incoming = self.reader.read(bytes).await?;
        let review = new_review_id()?;
        let mut session = self.session.lock().await;
        let next = session.now.received(&review, name, &incoming)?;
        let is_new = next.is_some();
        if let Some(next) = next {
            self.store.save_dossier(&next).await?;
            session.step(Arc::new(next), None);
        }
        Ok(Received {
            view: session.view(),
            review: is_new.then_some(review),
        })
    }

    /// What the person confirmed as a JSON Resume, in one language. Drafts are not in it.
    ///
    /// # Errors
    ///
    /// Fails if the profile cannot be written as JSON.
    pub async fn json_resume(&self, language: Language) -> Result<String, serde_json::Error> {
        let now = Arc::clone(&self.session.lock().await.now);
        json_resume::write(&now.profile.confirmed(), language)
    }

    /// Goes back one step. Without a step nothing happens.
    ///
    /// # Errors
    ///
    /// Fails if the profile cannot be stored. The profile is then as before.
    pub async fn undo(&self) -> Result<ProfileView, AppError> {
        let mut session = self.session.lock().await;
        if let Some(last) = session.before.last().cloned() {
            self.store.save_dossier(&last).await?;
            session.before.pop();
            let undone = std::mem::replace(&mut session.now, last);
            session.after.push(undone);
            session.writing = None;
        }
        Ok(session.view())
    }

    /// Repeats the last step that was undone. Without one nothing happens.
    ///
    /// # Errors
    ///
    /// Fails if the profile cannot be stored. The profile is then as before.
    pub async fn redo(&self) -> Result<ProfileView, AppError> {
        let mut session = self.session.lock().await;
        if let Some(next) = session.after.last().cloned() {
            self.store.save_dossier(&next).await?;
            session.after.pop();
            let last = std::mem::replace(&mut session.now, next);
            session.before.push(last);
            session.writing = None;
        }
        Ok(session.view())
    }
}

#[cfg(test)]
mod tests {
    use lg_core::dossier::Detail;
    use lg_core::language::Language;
    use lg_core::profile::{EntryKind, FactKind};

    use super::*;

    fn name(text: &str) -> [Change; 1] {
        [Change::WriteDetail {
            detail: Detail::Name,
            text: text.to_owned(),
        }]
    }

    /// One step of each kind that a person does while they write a profile.
    fn steps() -> Vec<Vec<Change>> {
        let id = |text: &str| text.to_owned();
        let fact = |name: &str, entry: Option<&str>| Change::AddFact {
            id: id(name),
            entry: entry.map(id),
            fact: FactKind::Statement,
            language: Language::Es,
            text: format!("Texto de {name}"),
            at: 0,
        };
        vec![
            name("Lucía Ferrer").to_vec(),
            vec![
                Change::AddEntry {
                    id: id("e1"),
                    kind: EntryKind::Job,
                    at: 0,
                },
                Change::WriteOrganization {
                    id: id("e1"),
                    text: id("Hotel Mirador"),
                },
            ],
            vec![fact("f1", Some("e1")), fact("f2", Some("e1"))],
            vec![Change::MoveFact {
                id: id("f1"),
                entry: None,
                at: 0,
            }],
            vec![Change::Star {
                id: id("f2"),
                starred: true,
            }],
            vec![Change::WriteWords {
                id: id("f1"),
                language: Language::En,
                text: id("A text"),
            }],
            vec![Change::Remove {
                ids: vec![id("e1")],
            }],
        ]
    }

    #[tokio::test]
    async fn every_step_can_be_undone_and_repeated() {
        let app = App::temporary(None).await.expect("an app");
        let mut states = vec![app.profile().await.dossier];
        for step in steps() {
            states.push(app.change(&step, None).await.expect("a step").dossier);
        }
        for state in states.iter().rev().skip(1) {
            assert_eq!(app.undo().await.expect("an undo").dossier, *state);
            assert_eq!(app.store.dossier().await.expect("a dossier"), **state);
        }
        let first = app.undo().await.expect("nothing to undo");
        assert_eq!(first.dossier, states[0]);
        assert!(!first.can_undo && first.can_redo);
        for state in &states[1..] {
            assert_eq!(app.redo().await.expect("a redo").dossier, *state);
        }
        assert!(!app.profile().await.can_redo);
    }

    #[tokio::test]
    async fn writing_in_one_field_is_one_step() {
        let app = App::temporary(None).await.expect("an app");
        for text in ["Lu", "Lucía", "Lucía Ferrer"] {
            app.change(&name(text), Some("name"))
                .await
                .expect("a change");
        }
        let view = app.undo().await.expect("an undo");
        assert_eq!(view.dossier.profile.person.name, "");
        assert!(!view.can_undo);
        // The field still has its focus, but the step that it went on with is gone.
        app.change(&name("Ana"), Some("name"))
            .await
            .expect("a change");
        let view = app.undo().await.expect("an undo");
        assert_eq!(view.dossier.profile.person.name, "");
    }

    #[tokio::test]
    async fn writing_in_another_field_is_another_step() {
        let app = App::temporary(None).await.expect("an app");
        app.change(&name("Ana"), Some("name"))
            .await
            .expect("a change");
        // The first text of the place says nothing new, so it makes no step.
        for text in ["", "León"] {
            let place = [Change::WriteDetail {
                detail: Detail::Place,
                text: text.to_owned(),
            }];
            app.change(&place, Some("place")).await.expect("a change");
        }
        let person = |view: &ProfileView| view.dossier.profile.person.clone();
        let view = app.undo().await.expect("an undo");
        assert_eq!(
            (person(&view).name.as_str(), person(&view).place.as_str()),
            ("Ana", "")
        );
        app.redo().await.expect("a redo");
        app.change(&name("Eva"), None).await.expect("a change");
        app.change(&name("Eva Ruiz"), Some("name"))
            .await
            .expect("a change");
        let view = app.undo().await.expect("an undo");
        assert_eq!(person(&view).name, "Eva");
    }

    #[tokio::test]
    async fn a_change_that_is_not_possible_leaves_no_step() {
        let app = App::temporary(None).await.expect("an app");
        let unknown = [Change::Remove {
            ids: vec!["f1".to_owned()],
        }];
        assert!(app.change(&unknown, None).await.is_err());
        app.change(&name(" "), None).await.expect("no difference");
        assert!(!app.profile().await.can_undo);
    }

    #[tokio::test]
    async fn the_profile_is_the_same_after_the_app_opens_again() {
        let folder = tempfile::tempdir().expect("a folder");
        let app = App::open(folder.path()).await.expect("a new app");
        for step in &steps()[..6] {
            app.change(step, None).await.expect("a step");
        }
        let last = app.profile().await.dossier;
        // The app ends without a goodbye, as in a crash.
        drop(app);
        let again = App::open(folder.path()).await.expect("the same folder");
        assert_eq!(again.profile().await.dossier, last);
    }
}
