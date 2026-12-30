//! What the open app remembers: the profile, the answers to forms, and one history of steps for everything that the
//! person changes. A step can be undone until the app closes.

use std::mem::discriminant;
use std::sync::Arc;

use lg_core::dossier::Dossier;
use lg_core::journal::Journal;
use lg_core::letter::Letter;
use lg_core::life::Life;
use lg_core::opening::Followed;
use lg_core::profile::Id;
use lg_core::reminder::{Interval, Reminder};
use lg_forms::answer::Library;
use lg_forms::form::{Answers, Form};
use lg_store::{SavedJob, Write};
use serde::Serialize;

use crate::help::Helps;
use crate::{App, AppError, ProfileView};

/// The most steps that can be undone.
const MOST_STEPS: usize = 100;

/// The other side of a step: what comes back when the person undoes it, or repeats it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Step {
    /// The whole profile, when the step changed it.
    pub(crate) profile: Option<Arc<Dossier>>,
    /// All answers to forms, when the step changed one.
    pub(crate) library: Option<Arc<Library>>,
    /// The jobs that it changed.
    pub(crate) jobs: Vec<JobStep>,
    /// The company that the person started or stopped following.
    pub(crate) company: Option<CompanyStep>,
}

/// The other side of one company.
#[derive(Clone, Debug)]
pub(crate) struct CompanyStep {
    /// The name of its board.
    board: String,
    /// The company with its jobs, or nothing when the person did not follow it.
    followed: Option<Arc<Followed>>,
}

/// The other side of one job.
#[derive(Clone, Debug)]
pub(crate) enum JobStep {
    /// Its content, or nothing when it did not exist. The application to a job that is there does not move.
    Content(Id, Option<Arc<SavedJob>>),
    /// Where its application was.
    Life(Id, Life),
    /// What the person said in its form. The questions that arrived meanwhile stay.
    Answers(Id, Answers),
    /// Its letter.
    Letter(Id, Letter),
    /// When the app reminds the person of it.
    Reminder(Id, Reminder),
    /// Its notes and contacts.
    Journal(Id, Journal),
}

impl JobStep {
    fn is_like(&self, other: &Self) -> bool {
        self.id() == other.id() && discriminant(self) == discriminant(other)
    }

    fn id(&self) -> &Id {
        match self {
            Self::Content(id, _)
            | Self::Life(id, _)
            | Self::Answers(id, _)
            | Self::Letter(id, _)
            | Self::Reminder(id, _)
            | Self::Journal(id, _) => id,
        }
    }
}

impl Step {
    pub(crate) fn job(id: &str, before: Option<SavedJob>) -> Self {
        Self::jobs(vec![JobStep::Content(id.to_owned(), before.map(Arc::new))])
    }

    pub(crate) fn jobs(jobs: Vec<JobStep>) -> Self {
        Self {
            jobs,
            ..Self::default()
        }
    }

    pub(crate) fn company(board: String, before: Option<Followed>) -> Self {
        Self {
            company: Some(CompanyStep {
                board,
                followed: before.map(Arc::new),
            }),
            ..Self::default()
        }
    }

    /// Whether both changed the same things, for a person that goes on writing in the same place.
    fn has_target_of(&self, other: &Self) -> bool {
        let board = |step: &Self| step.company.as_ref().map(|company| company.board.clone());
        self.profile.is_some() == other.profile.is_some()
            && self.library.is_some() == other.library.is_some()
            && board(self) == board(other)
            && self.jobs.len() == other.jobs.len()
            && self
                .jobs
                .iter()
                .zip(&other.jobs)
                .all(|(one, other)| one.is_like(other))
    }

    /// What the step puts back. The forms are read first, because only the answers of a form come back.
    fn writes<'a>(&'a self, forms: &'a [(Id, Form)]) -> Vec<Write<'a>> {
        let jobs = self.jobs.iter().filter_map(|job| match job {
            JobStep::Content(_, Some(saved)) => Some(Write::Job(saved)),
            JobStep::Content(id, None) => Some(Write::NoJob(id)),
            JobStep::Life(id, life) => Some(Write::Life(id, life)),
            JobStep::Letter(id, letter) => Some(Write::Letter(id, letter)),
            JobStep::Reminder(id, reminder) => Some(Write::Reminder(id, *reminder)),
            JobStep::Journal(id, journal) => Some(Write::Journal(id, journal)),
            JobStep::Answers(..) => None,
        });
        let company = self.company.iter().map(|company| match &company.followed {
            Some(followed) => Write::Followed(followed),
            None => Write::NoCompany(&company.board),
        });
        self.profile
            .iter()
            .map(|profile| Write::Dossier(profile))
            .chain(self.library.iter().map(|library| Write::Library(library)))
            .chain(jobs)
            .chain(company)
            .chain(forms.iter().map(|(id, form)| Write::Form(id, form)))
            .collect()
    }
}

/// The profile and the answers now, and the steps around them. The jobs of now are in the database.
#[derive(Debug, Default)]
pub(crate) struct Session {
    pub(crate) profile: Arc<Dossier>,
    pub(crate) library: Arc<Library>,
    /// How long the app waits after a sending before it reminds.
    pub(crate) interval: Interval,
    /// The requests to a model that wait for an answer.
    pub(crate) helps: Helps,
    /// How many times other data took the place of everything. Who does a slow work without the session compares it, so
    /// nothing from before arrives later.
    pub(crate) era: u64,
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
    /// The jobs whose applications, answers or letters moved.
    pub applications: Vec<Id>,
    /// The saved answers or paragraphs moved.
    pub library: bool,
    /// The person follows a company again, or not any more.
    pub companies: bool,
}

/// The two ways through the history.
#[derive(Clone, Copy)]
enum Way {
    Back,
    Forth,
}

impl Session {
    pub(crate) fn new(profile: Dossier, library: Library, interval: Interval) -> Self {
        Self {
            profile: Arc::new(profile),
            library: Arc::new(library),
            interval,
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
                ..Step::default()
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
        let mut forms = Vec::new();
        let mut library = false;
        let mut companies = false;
        if let Some(step) = session.side(way).last().cloned() {
            let mut other = Step::default();
            if let Some(CompanyStep { board, .. }) = &step.company {
                companies = true;
                other.company = Some(CompanyStep {
                    board: board.clone(),
                    followed: self.store.company(board).await?.map(Arc::new),
                });
            }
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
                    JobStep::Letter(..) => {
                        let now = now.ok_or_else(|| AppError::NoJob(id.clone()))?;
                        applications.push(id.clone());
                        JobStep::Letter(id, now.letter)
                    }
                    JobStep::Reminder(..) => {
                        let now = now.ok_or_else(|| AppError::NoJob(id.clone()))?;
                        applications.push(id.clone());
                        JobStep::Reminder(id, now.reminder)
                    }
                    JobStep::Journal(..) => {
                        let now = now.ok_or_else(|| AppError::NoJob(id.clone()))?;
                        applications.push(id.clone());
                        JobStep::Journal(id, now.journal)
                    }
                    JobStep::Answers(_, answers) => {
                        let now = now.ok_or_else(|| AppError::NoJob(id.clone()))?;
                        applications.push(id.clone());
                        let form = Form {
                            answers: answers.clone(),
                            ..now.form.clone()
                        };
                        forms.push((id.clone(), form));
                        JobStep::Answers(id, now.form.answers)
                    }
                });
            }
            // One step can move an application and its reminder.
            applications.dedup();
            self.store.write(&step.writes(&forms)).await?;
            session.side(way).pop();
            if let Some(last) = step.library {
                library = true;
                other.library = Some(std::mem::replace(&mut session.library, last));
            }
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
            library,
            companies,
        })
    }
}
