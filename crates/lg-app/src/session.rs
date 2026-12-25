//! What the open app remembers: the profile, and one history of steps for everything that the person changes. A step
//! can be undone until the app closes.

use std::sync::Arc;

use lg_core::dossier::Dossier;
use lg_core::life::Life;
use lg_core::profile::Id;
use lg_store::{SavedJob, Write};
use serde::Serialize;

use crate::{App, AppError, ProfileView};

/// The most steps that can be undone.
const MOST_STEPS: usize = 100;

/// The other side of a step: what comes back when the person undoes it, or repeats it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Step {
    /// The whole profile, when the step changed it.
    pub(crate) profile: Option<Arc<Dossier>>,
    /// The jobs that it changed.
    pub(crate) jobs: Vec<JobStep>,
}

/// The other side of one job.
#[derive(Clone, Debug)]
pub(crate) enum JobStep {
    /// Its content, or nothing when it did not exist. The application to a job that is there does not move.
    Content(Id, Option<Arc<SavedJob>>),
    /// Where its application was.
    Life(Id, Life),
}

impl JobStep {
    fn id(&self) -> &Id {
        match self {
            Self::Content(id, _) | Self::Life(id, _) => id,
        }
    }
}

impl Step {
    pub(crate) fn job(id: &str, before: Option<SavedJob>) -> Self {
        Self::jobs(vec![JobStep::Content(id.to_owned(), before.map(Arc::new))])
    }

    pub(crate) fn jobs(jobs: Vec<JobStep>) -> Self {
        Self {
            profile: None,
            jobs,
        }
    }

    /// Whether both changed the same things, for a person that goes on writing in the same place.
    fn has_target_of(&self, other: &Self) -> bool {
        self.profile.is_some() == other.profile.is_some()
            && self
                .jobs
                .iter()
                .map(JobStep::id)
                .eq(other.jobs.iter().map(JobStep::id))
    }

    fn writes(&self) -> Vec<Write<'_>> {
        let jobs = self.jobs.iter().map(|job| match job {
            JobStep::Content(_, Some(saved)) => Write::Job(saved),
            JobStep::Content(id, None) => Write::NoJob(id),
            JobStep::Life(id, life) => Write::Life(id, life),
        });
        self.profile
            .iter()
            .map(|profile| Write::Dossier(profile))
            .chain(jobs)
            .collect()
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
    /// The job that came back, changed or went away, if the step has one.
    pub job: Option<Id>,
    /// The jobs whose applications moved.
    pub applications: Vec<Id>,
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
                .is_some_and(|last| last.has_target_of(&step));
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
        self.remember(
            Step {
                profile: Some(last),
                jobs: Vec::new(),
            },
            writing,
        );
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
        let mut content = None;
        let mut applications = Vec::new();
        if let Some(step) = session.side(way).last().cloned() {
            let mut other = Step::default();
            for job in &step.jobs {
                let id = job.id().clone();
                let now = self.store.job(&id).await?;
                other.jobs.push(match job {
                    JobStep::Content(..) => {
                        content = Some(id.clone());
                        JobStep::Content(id, now.map(Arc::new))
                    }
                    JobStep::Life(..) => {
                        let now = now.ok_or_else(|| AppError::NoJob(id.clone()))?;
                        applications.push(id.clone());
                        JobStep::Life(id, now.life)
                    }
                });
            }
            self.store.write(&step.writes()).await?;
            session.side(way).pop();
            if let Some(profile) = step.profile {
                other.profile = Some(std::mem::replace(&mut session.profile, profile));
            }
            match way {
                Way::Back => session.after.push(other),
                Way::Forth => session.before.push(other),
            }
            session.writing = None;
            // An application can wait for its documents again.
            self.wake.notify_one();
        }
        Ok(Moved {
            view: ProfileView::of(&session),
            job: content,
            applications,
        })
    }
}
