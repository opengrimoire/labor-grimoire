//! What the open app remembers: the profile, and one history of steps for everything that the person changes. A step
//! can be undone until the app closes.

use std::sync::Arc;

use lg_core::dossier::Dossier;
use lg_core::profile::Id;
use lg_store::SavedJob;
use serde::Serialize;

use crate::{App, AppError, ProfileView};

/// The most steps that can be undone.
const MOST_STEPS: usize = 100;

/// The other side of a step: what comes back when the person undoes it, or repeats it.
#[derive(Clone, Debug)]
pub(crate) enum Step {
    /// The whole profile.
    Profile(Arc<Dossier>),
    /// One job, or nothing when it did not exist.
    Job(Id, Option<Arc<SavedJob>>),
    /// The profile and one job, for a fact that the person wrote as the answer to a requirement.
    Both(Arc<Dossier>, Arc<SavedJob>),
}

impl Step {
    /// What the step changed, for a person that goes on writing in the same place.
    fn target(&self) -> Option<&str> {
        match self {
            Self::Profile(_) => None,
            Self::Job(id, _) => Some(id),
            Self::Both(_, job) => Some(&job.id),
        }
    }
}

/// The profile now and the steps around it. The jobs of now are in the database.
#[derive(Debug, Default)]
pub(crate) struct Session {
    pub(crate) profile: Arc<Dossier>,
    before: Vec<Step>,
    after: Vec<Step>,
    /// The field that the last step wrote in, while the person still writes there.
    writing: Option<String>,
}

/// Which steps are possible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Steps {
    /// A step can be undone.
    pub can_undo: bool,
    /// A step that was undone can come back.
    pub can_redo: bool,
}

/// What an undo or a redo did.
#[derive(Clone, Debug, Serialize)]
pub struct Moved {
    /// The profile now.
    pub view: ProfileView,
    /// The job that came back, changed or went away. Nothing means that the step was one of the profile.
    pub job: Option<Id>,
}

/// The two ways through the history.
#[derive(Clone, Copy)]
enum Way {
    Back,
    Forth,
}

impl Session {
    pub(crate) fn new(profile: Dossier) -> Self {
        Self {
            profile: Arc::new(profile),
            ..Self::default()
        }
    }

    pub(crate) fn steps(&self) -> Steps {
        Steps {
            can_undo: !self.before.is_empty(),
            can_redo: !self.after.is_empty(),
        }
    }

    /// Remembers what a step replaced. A step with the same name of `writing` as the last one is a part of it.
    pub(crate) fn remember(&mut self, step: Step, writing: Option<&str>) {
        let goes_on = writing.is_some()
            && self.writing.as_deref() == writing
            && self
                .before
                .last()
                .is_some_and(|last| last.target() == step.target());
        if !goes_on {
            self.before.push(step);
            if self.before.len() > MOST_STEPS {
                self.before.remove(0);
            }
        }
        self.after.clear();
        self.writing = writing.map(str::to_owned);
    }

    /// Puts a new profile in the place of this one.
    pub(crate) fn replace(&mut self, next: Dossier, writing: Option<&str>) {
        let last = std::mem::replace(&mut self.profile, Arc::new(next));
        self.remember(Step::Profile(last), writing);
    }

    fn side(&mut self, way: Way) -> &mut Vec<Step> {
        match way {
            Way::Back => &mut self.before,
            Way::Forth => &mut self.after,
        }
    }
}

impl App {
    /// Goes back one step. Without a step nothing happens.
    ///
    /// # Errors
    ///
    /// Fails if the step cannot be stored. Everything is then as before.
    pub async fn undo(&self) -> Result<Moved, AppError> {
        self.go(Way::Back).await
    }

    /// Repeats the last step that was undone. Without one nothing happens.
    ///
    /// # Errors
    ///
    /// Fails if the step cannot be stored. Everything is then as before.
    pub async fn redo(&self) -> Result<Moved, AppError> {
        self.go(Way::Forth).await
    }

    async fn go(&self, way: Way) -> Result<Moved, AppError> {
        let mut session = self.session.lock().await;
        let mut touched = None;
        if let Some(step) = session.side(way).last().cloned() {
            let other = match step {
                Step::Profile(profile) => {
                    self.store.save_dossier(&profile).await?;
                    Step::Profile(std::mem::replace(&mut session.profile, profile))
                }
                Step::Both(profile, job) => {
                    let now = self.saved_job(&job.id).await?;
                    self.store.save_both(&profile, &job).await?;
                    touched = Some(job.id.clone());
                    let profile = std::mem::replace(&mut session.profile, profile);
                    Step::Both(profile, Arc::new(now))
                }
                Step::Job(id, job) => {
                    let now = self.store.job(&id).await?.map(Arc::new);
                    match job {
                        Some(job) => self.store.save_job(&job).await?,
                        None => self.store.remove_job(&id).await?,
                    }
                    touched = Some(id.clone());
                    Step::Job(id, now)
                }
            };
            session.side(way).pop();
            match way {
                Way::Back => session.after.push(other),
                Way::Forth => session.before.push(other),
            }
            session.writing = None;
        }
        Ok(Moved {
            view: ProfileView::of(&session),
            job: touched,
        })
    }
}
