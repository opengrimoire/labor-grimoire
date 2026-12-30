//! What the person does with the application to a job.

use std::collections::BTreeSet;

use jiff::civil::Date;
use lg_core::change::ChangeError;
use lg_core::life::{Closed, Event, Outcome, Sending, Stage};
use lg_core::profile::Id;
use lg_core::reminder::Reminder;
use lg_forms::plan::State;
use lg_store::{Copy, SavedJob, Sent, SentAnswer, Write};
use serde::{Deserialize, Serialize};

use crate::answers::{Answering, Application};
use crate::prepare::is_current;
use crate::session::{JobStep, Session, Step};
use crate::{App, AppError, JobRow, Steps, new_id};

/// Something that the person says about applications. Without a day it is today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Happened {
    /// The app has to make the documents.
    Prepare,
    /// The person sent it.
    Send {
        /// The day.
        on: Option<Date>,
    },
    /// The person sent it on another day than the app says.
    Correct {
        /// The right day.
        on: Date,
    },
    /// The employer answered.
    Talk,
    /// It ended.
    Close {
        /// How.
        outcome: Outcome,
        /// The day.
        on: Option<Date>,
    },
    /// The last event was a mistake.
    Back,
}

/// When the person wants to think of an application again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "remind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Remind {
    /// The person wrote to the employer today, so the app waits as long as after a sending.
    Later,
    /// On a day.
    On {
        /// The day.
        day: Date,
    },
    /// Not any more.
    Never,
}

/// Rows of the list that are new after a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rows {
    /// The rows.
    pub jobs: Vec<JobRow>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

impl App {
    /// Moves the applications to some jobs. One where this is not possible stays as it is, so a second click does
    /// nothing. It is one step of undo for all of them.
    ///
    /// # Errors
    ///
    /// Fails if a job does not exist, the day did not come yet, a file that was sent cannot be read or something cannot
    /// be stored. Everything is then as before.
    pub async fn happen(&self, ids: &[Id], happened: Happened) -> Result<Rows, AppError> {
        let today = self.now().date();
        if let Happened::Send { on: Some(day) }
        | Happened::Correct { on: day }
        | Happened::Close { on: Some(day), .. } = happened
            && day > today
        {
            return Err(ChangeError::Unfit.into());
        }
        // The files cannot change while the copy is made.
        let _folder = match happened {
            Happened::Send { .. } => Some(self.folder.lock().await),
            _ => None,
        };
        let mut session = self.session.lock().await;
        let answering = self.answering(&session);
        let mut jobs = Vec::new();
        let mut before = Vec::new();
        let mut copies = Vec::new();
        for id in ids.iter().collect::<BTreeSet<_>>() {
            let mut saved = self.saved_job(id).await?;
            let event = match happened {
                Happened::Prepare => Event::Prepare,
                Happened::Send { on } => Event::Send(Sending {
                    on: on.unwrap_or(today),
                    copy: new_id('c')?,
                }),
                Happened::Correct { on } => Event::Correct(on),
                Happened::Talk => Event::Talk,
                Happened::Close { outcome, on } => Event::Close(Closed {
                    outcome,
                    on: on.unwrap_or(today),
                }),
                Happened::Back => Event::Back,
            };
            let sent = match &event {
                Event::Send(sending) => Some(sending.copy.clone()),
                _ => None,
            };
            let next = match saved.life.next(event) {
                // Without files it was sent from the list, so it goes back there.
                Ok(next)
                    if next.stage == (Stage::Prepared { failed: None })
                        && happened == Happened::Back
                        && saved.files.is_none() =>
                {
                    next.next(Event::Back)
                }
                next => next,
            };
            // The same day again is not a step.
            if let Ok(next) = next
                && next != saved.life
            {
                if let Some(copy) = sent {
                    copies.push(self.copy_of(&session, &answering, &saved, copy).await?);
                }
                let last = std::mem::replace(&mut saved.life, next);
                before.push(JobStep::Life(saved.id.clone(), last));
                // The day was for the time before this event.
                let restarts = matches!(happened, Happened::Send { .. } | Happened::Talk);
                if restarts && saved.reminder != Reminder::Usual {
                    let last = std::mem::take(&mut saved.reminder);
                    before.push(JobStep::Reminder(saved.id.clone(), last));
                }
            }
            jobs.push(saved);
        }
        if !before.is_empty() {
            let lives = jobs.iter().map(|saved| Write::Life(&saved.id, &saved.life));
            let reminders = before.iter().filter_map(|step| match step {
                JobStep::Reminder(id, _) => Some(Write::Reminder(id, Reminder::Usual)),
                _ => None,
            });
            let writes: Vec<Write<'_>> = copies
                .iter()
                .map(Write::Copy)
                .chain(lives)
                .chain(reminders)
                .collect();
            self.store.write(&writes).await?;
            session.remember(Step::jobs(before), None);
            self.wake.notify_one();
        }
        Ok(Rows {
            jobs: jobs
                .iter()
                .map(|saved| self.row_of(&answering, saved))
                .collect(),
            steps: session.steps(),
        })
    }

    /// Says when the app reminds the person of an application that was sent.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, its application was not sent or ended, or it cannot be stored. Everything is
    /// then as before.
    pub async fn remind(&self, id: &str, remind: Remind) -> Result<Rows, AppError> {
        let mut session = self.session.lock().await;
        let answering = self.answering(&session);
        let mut saved = self.saved_job(id).await?;
        if saved.life.closed.is_some() || saved.life.sending().is_none() {
            return Err(ChangeError::Unfit.into());
        }
        let reminder = match remind {
            Remind::Later => Reminder::On {
                day: session.interval.after(answering.today),
            },
            Remind::On { day } => Reminder::On { day },
            Remind::Never => Reminder::None,
        };
        if saved.reminder != reminder {
            self.store
                .write(&[Write::Reminder(&saved.id, reminder)])
                .await?;
            let last = std::mem::replace(&mut saved.reminder, reminder);
            session.remember(
                Step::jobs(vec![JobStep::Reminder(saved.id.clone(), last)]),
                None,
            );
        }
        Ok(Rows {
            jobs: vec![self.row_of(&answering, &saved)],
            steps: session.steps(),
        })
    }

    /// The files and the answers that exist now, as they are. Nothing is made again here, because the person already
    /// sent them.
    ///
    /// After a failure the app shows no files, so the person cannot have sent one of them. Files that are older than the
    /// last change are the ones that the person had, and the copy says it.
    async fn copy_of(
        &self,
        session: &Session,
        answering: &Answering,
        saved: &SavedJob,
        id: Id,
    ) -> Result<Copy, AppError> {
        let failed = matches!(saved.life.stage, Stage::Prepared { failed: Some(_) });
        let (files, has_old_files) = match &saved.files {
            Some(files) if !failed => {
                let maker = self.maker_now(session, &saved.id).await?;
                let is_current = is_current(maker, files.clone()).await?;
                let found = self.documents.read(&saved.id, files.clone()).await?;
                let has_old = !is_current && !found.is_empty();
                (found, has_old)
            }
            _ => (Vec::new(), false),
        };
        Ok(Copy {
            id,
            content: Sent {
                about: saved.job.about.clone(),
                posting: saved.posting.to_string(),
                answers: sent_answers(answering, saved),
                letter: answering.letter(&Application::from(saved)).text(),
                has_old_files,
            },
            files,
        })
    }
}

/// The answers that were ready, with the words of the form.
fn sent_answers(answering: &Answering, saved: &SavedJob) -> Vec<SentAnswer> {
    answering
        .fields(&Application::from(saved))
        .into_iter()
        .filter_map(|field| match field.state {
            // The files are in the copy.
            State::Ready { proposal } if !proposal.text.is_empty() => Some(SentAnswer {
                section: field.asked.question.section,
                question: field.asked.question.label,
                answer: proposal.text,
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;
    use jiff::civil::date;
    use lg_core::change::Change;
    use lg_core::dossier::Detail;
    use lg_core::life::Shown;

    use super::*;

    const POSTING: &str = "Soldadora o soldador\n\nRequisitos:\n- Soldadura\n";

    async fn app() -> App {
        let app = App::temporary(None).await.expect("an app");
        name(&app, "Lucía Ferrer").await;
        app
    }

    async fn name(app: &App, text: &str) {
        let change = Change::WriteDetail {
            detail: Detail::Name,
            text: text.to_owned(),
        };
        app.change(&[change], None).await.expect("a name");
    }

    async fn job(app: &App) -> Id {
        app.add_job(POSTING).await.expect("a job").view.row.id
    }

    async fn happen(app: &App, id: &Id, happened: Happened) -> JobRow {
        let rows = app
            .happen(std::slice::from_ref(id), happened)
            .await
            .expect("a step");
        rows.jobs.into_iter().next().expect("the job")
    }

    async fn prepare(app: &App, id: &Id, done: usize) {
        happen(app, id, Happened::Prepare).await;
        work(app, done).await;
    }

    /// Lets the app work until it finished one more application than before.
    async fn work(app: &App, done: usize) {
        let worker = app.clone();
        let work = tokio::spawn(async move { worker.work(|error| panic!("{error}")).await });
        app.progress(done).await.expect("the end");
        work.abort();
        // It has the app until it ends.
        assert!(work.await.is_err());
    }

    async fn copy(app: &App, id: &Id) -> Copy {
        let life = app.saved_job(id).await.expect("a job").life;
        let copy = &life.sending().expect("it was sent").copy;
        let copy = app.store.copy(copy).await.expect("a store");
        copy.expect("the copy")
    }

    fn end(on: Option<Date>) -> Happened {
        Happened::Close {
            outcome: Outcome::Rejected,
            on,
        }
    }

    #[tokio::test]
    async fn what_was_sent_never_changes() {
        let app = app().await;
        let id = job(&app).await;
        prepare(&app, &id, 0).await;
        let folder = app.documents.of(&id);
        let pdf = std::fs::read(folder.join("Lucía Ferrer CV.pdf")).expect("a PDF");
        let row = happen(&app, &id, Happened::Send { on: None }).await;
        assert_eq!(row.state, Shown::Sent);
        assert_eq!(row.sent, Some(app.now().date()));

        let sent = copy(&app, &id).await;
        assert_eq!(sent.content.posting, POSTING.trim_end());
        let names: Vec<&str> = sent.files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["Lucía Ferrer CV.docx", "Lucía Ferrer CV.pdf"]);
        assert_eq!(sent.files[1].bytes, pdf);

        // The person changes their name, and makes the documents again after a mistake.
        name(&app, "Lucía Ferrer Montes").await;
        assert_eq!(copy(&app, &id).await, sent);
        happen(&app, &id, Happened::Talk).await;
        happen(&app, &id, end(None)).await;
        assert_eq!(copy(&app, &id).await, sent);
        for _ in 0..3 {
            happen(&app, &id, Happened::Back).await;
        }
        prepare(&app, &id, 1).await;
        happen(&app, &id, Happened::Send { on: None }).await;
        let again = copy(&app, &id).await;
        assert_eq!(again.files[1].name, "Lucía Ferrer Montes CV.pdf");
        assert_ne!(again.id, sent.id);
        assert_eq!(app.store.copy(&sent.id).await.expect("a store"), Some(sent));
    }

    #[tokio::test]
    async fn an_application_keeps_its_copy_after_a_restart() {
        let folder = tempfile::tempdir().expect("a folder");
        let app = App::open(folder.path()).await.expect("an app");
        name(&app, "Lucía Ferrer").await;
        let (sent, forgotten) = (job(&app).await, {
            let other = app.add_job("Otro puesto").await.expect("a job");
            other.view.row.id
        });
        prepare(&app, &sent, 0).await;
        for id in [&sent, &forgotten] {
            happen(&app, id, Happened::Send { on: None }).await;
        }
        let kept = copy(&app, &sent).await;
        let lost = copy(&app, &forgotten).await;
        happen(&app, &sent, end(Some(app.now().date()))).await;
        happen(&app, &forgotten, Happened::Back).await;
        // An undo can still need it.
        assert!(app.store.copy(&lost.id).await.expect("a store").is_some());
        // The app closes with work that waits.
        happen(&app, &forgotten, Happened::Prepare).await;
        drop(app);

        let app = App::open(folder.path()).await.expect("the same data");
        work(&app, 0).await;
        assert_eq!(copy(&app, &sent).await, kept);
        assert_eq!(app.store.copy(&lost.id).await.expect("a store"), None);
    }

    #[tokio::test]
    async fn a_day_that_did_not_come_yet_is_refused() {
        let morning = date(2026, 3, 10)
            .at(9, 0, 0, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::UTC);
        let app = app().await.at(morning.expect("a moment"));
        let id = job(&app).await;
        let on = Some(date(2026, 3, 11));
        let correct = Happened::Correct {
            on: date(2026, 3, 11),
        };
        for happened in [Happened::Send { on }, correct, end(on)] {
            let refused = app.happen(std::slice::from_ref(&id), happened).await;
            assert!(matches!(refused, Err(AppError::Change(ChangeError::Unfit))));
        }
        let on = Some(date(2026, 3, 2));
        let row = happen(&app, &id, Happened::Send { on }).await;
        assert_eq!((row.state, row.sent), (Shown::Sent, on));
    }

    #[tokio::test]
    async fn a_second_click_changes_nothing_and_is_no_step() {
        let app = app().await;
        let id = job(&app).await;
        let on = Some(app.now().date());
        happen(&app, &id, Happened::Send { on }).await;
        let sent = copy(&app, &id).await;
        for happened in [Happened::Send { on }, Happened::Prepare] {
            assert_eq!(happen(&app, &id, happened).await.state, Shown::Sent);
        }
        assert_eq!(copy(&app, &id).await, sent);
        // One undo takes back the only step, and a redo brings the same copy.
        app.undo().await.expect("an undo");
        let row = app.job(&id).await.expect("a job").row;
        assert_eq!(row.state, Shown::Saved);
        app.redo().await.expect("a redo");
        assert_eq!(copy(&app, &id).await, sent);
    }

    #[tokio::test]
    async fn another_day_of_sending_keeps_the_copy() {
        let app = app().await;
        let id = job(&app).await;
        let today = app.now().date();
        let earlier = today.saturating_sub(7.days());
        happen(&app, &id, Happened::Send { on: None }).await;
        let sent = copy(&app, &id).await;
        let row = happen(&app, &id, Happened::Correct { on: earlier }).await;
        assert_eq!((row.sent, row.next), (Some(earlier), Some(today)));
        assert_eq!(copy(&app, &id).await, sent);
        // The same day again is no step, so one undo takes back the change.
        happen(&app, &id, Happened::Correct { on: earlier }).await;
        app.undo().await.expect("an undo");
        let row = app.job(&id).await.expect("a job").row;
        assert_eq!((row.state, row.sent), (Shown::Sent, Some(today)));
    }

    #[tokio::test]
    async fn an_application_without_files_goes_back_to_the_list() {
        let app = app().await;
        let id = job(&app).await;
        happen(&app, &id, Happened::Send { on: None }).await;
        assert!(copy(&app, &id).await.files.is_empty());
        let row = happen(&app, &id, Happened::Back).await;
        assert_eq!(row.state, Shown::Saved);
    }

    async fn files(app: &App, id: &Id) -> Vec<String> {
        let view = app.files(id, |_| ()).await.expect("the files");
        view.files.into_iter().map(|file| file.name).collect()
    }

    #[tokio::test]
    async fn a_copy_says_when_its_files_are_older_than_the_last_change() {
        let app = app().await;
        let id = job(&app).await;
        prepare(&app, &id, 0).await;
        name(&app, "Lucía Ferrer Montes").await;
        happen(&app, &id, Happened::Send { on: None }).await;
        let old = copy(&app, &id).await;
        assert_eq!(old.files[1].name, "Lucía Ferrer CV.pdf");
        assert!(old.content.has_old_files);

        // A job that is only saved gets no new files, and it does not offer the old ones as if they were of today.
        for _ in 0..2 {
            happen(&app, &id, Happened::Back).await;
        }
        assert!(files(&app, &id).await.is_empty());
        name(&app, "Lucía Ferrer").await;
        assert_eq!(files(&app, &id).await.len(), 2);
        happen(&app, &id, Happened::Send { on: None }).await;
        assert!(!copy(&app, &id).await.content.has_old_files);
    }

    #[tokio::test]
    async fn after_a_failure_the_copy_has_no_files() {
        let app = app().await;
        let id = job(&app).await;
        prepare(&app, &id, 0).await;
        name(&app, "Lucía Ferrer Montes").await;
        let place = app.documents.of(&id).join("Lucía Ferrer Montes CV.docx");
        std::fs::create_dir(&place).expect("a folder in the place of a file");
        assert!(files(&app, &id).await.is_empty());
        happen(&app, &id, Happened::Send { on: None }).await;
        let sent = copy(&app, &id).await;
        assert_eq!((sent.files.len(), sent.content.has_old_files), (0, false));
    }

    #[tokio::test]
    async fn files_of_a_job_that_went_back_meanwhile_are_known() {
        let app = app().await;
        let id = job(&app).await;
        prepare(&app, &id, 0).await;
        name(&app, "Lucía Ferrer Montes").await;
        happen(&app, &id, Happened::Back).await;
        // The work started before the step back.
        let stored = app
            .make(&id, false, &|error: &AppError| panic!("{error}"))
            .await;
        assert!(!stored.expect("the work"));
        let expected = ["Lucía Ferrer Montes CV.pdf", "Lucía Ferrer Montes CV.docx"];
        assert_eq!(files(&app, &id).await, expected);
        let row = app.saved_job(&id).await.expect("a job").life;
        assert_eq!(row.stage, Stage::Saved);
    }

    #[tokio::test]
    async fn a_new_event_forgets_the_day_of_the_reminder() {
        let app = app().await;
        let id = job(&app).await;
        let reminder = async || app.saved_job(&id).await.expect("a job").reminder;
        happen(&app, &id, Happened::Send { on: None }).await;
        app.remind(&id, Remind::Never).await.expect("no reminder");
        assert_eq!(reminder().await, Reminder::None);
        happen(&app, &id, Happened::Talk).await;
        assert_eq!(reminder().await, Reminder::Usual);
        app.undo().await.expect("the step before");
        assert_eq!(reminder().await, Reminder::None);
        happen(&app, &id, Happened::Back).await;
        happen(&app, &id, Happened::Send { on: None }).await;
        assert_eq!(reminder().await, Reminder::Usual);
    }
}
