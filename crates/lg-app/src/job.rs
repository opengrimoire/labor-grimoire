//! The saved jobs: a pasted posting, what the app read in it, and what the person corrected.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::Date;
use lg_core::change::{Change, ChangeError};
use lg_core::journal::Journal;
use lg_core::language::Language;
use lg_core::letter::Letter;
use lg_core::life::{Action, Closed, Failed, Life, Shown, Stage};
use lg_core::profile::{FactKind, Id, Profile};
use lg_core::reminder::{Interval, Reminder};
use lg_core::text::{comparable, is_same};
use lg_forms::form::Form;
use lg_jobs::address::{address, addresses};
use lg_jobs::job::{About, Asked, Job, JobChange, first_lines, offered, posting};
use lg_jobs::plan::Decision;
use lg_jobs::requirement::{Condition, Weight};
use lg_jobs::warning::{Region, Sign, Warning, region, warnings};
use lg_match::cover::cover;
use lg_store::{ListedJob, SavedJob, Write};
use serde::{Deserialize, Serialize};

use crate::cv::spawn;
use crate::open::Target;
use crate::same_job::is_same_job;
use crate::session::{Moved, Session, Step, Steps};
use crate::{App, AppError, ProfileView, new_id};

/// A job in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JobRow {
    /// Its name.
    pub id: Id,
    /// The day when the person saved it.
    pub added: Date,
    /// The first words of the posting, for a job without a title.
    pub opening: String,
    /// The fields.
    pub about: About,
    /// Where the application is.
    pub state: Shown,
    /// What the person can say about it now.
    pub can: Vec<Action>,
    /// Why the app could not make its documents.
    pub failed: Option<Failed>,
    /// The day when the person sent it.
    pub sent: Option<Date>,
    /// The day to write to the employer again.
    pub next: Option<Date>,
    /// How it ended, and when.
    pub closed: Option<Closed>,
}

/// All jobs as the interface shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JobsView {
    /// The last one that was saved is first.
    pub jobs: Vec<JobRow>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

/// A part of the posting, with the requirements and the warnings that it belongs to. All parts together are the whole
/// text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Piece {
    /// The text.
    pub text: String,
    /// Two requirements can share words.
    pub requirements: Vec<Id>,
    /// They can share words with a requirement.
    pub warnings: Vec<Sign>,
}

/// Words that the person should know before they answer, as the interface shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WarningView {
    /// What the words ask or offer.
    pub sign: Sign,
    /// The words of the posting.
    pub text: String,
}

/// Something that the posting asks, as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AskedView {
    /// Its name.
    pub id: Id,
    /// The words of the posting.
    pub text: String,
    /// What kind of condition it is, when it is one that can exclude a person.
    pub condition: Option<Condition>,
    /// How much the employer wants it.
    pub weight: Weight,
    /// Whether it counts.
    pub relevant: bool,
    /// The person looked at the mark. Until then it is a proposal of the app.
    pub is_confirmed: bool,
}

/// One job as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JobView {
    /// The job without its requirements.
    #[serde(flatten)]
    pub row: JobRow,
    /// What the posting asks, in the order of its text.
    pub requirements: Vec<AskedView>,
    /// Signs of a scam and limits on who can apply, in the order of the text. A posting without them is not a safe one.
    pub warnings: Vec<WarningView>,
    /// Where the job is, when its labor law is known and the posting leaves no doubt.
    pub region: Option<Region>,
    /// The posting.
    pub pieces: Vec<Piece>,
    /// Its first short lines, as an offer for a field that is empty.
    pub lines: Vec<String>,
    /// The addresses in it, as an offer for where to apply.
    pub addresses: Vec<String>,
    /// The other jobs of the company.
    pub others: OtherJobs,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

/// A fact that the person writes because a requirement has none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAnswer {
    /// The requirement that it answers.
    pub requirement: Id,
    /// The new name of the fact.
    pub id: Id,
    /// The job or study where it belongs, or none when it belongs to the person.
    pub entry: Option<Id>,
    /// What it says.
    pub fact: FactKind,
    /// The language of the text.
    pub language: Language,
    /// The text.
    pub text: String,
}

/// What a pasted posting did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AddedJob {
    /// The job of this posting.
    pub view: JobView,
    /// Whether it is a new one. The same text again gives the job that has it.
    pub is_new: bool,
}

/// Divides a posting where a requirement or a warning starts or ends.
fn pieces(posting: &str, requirements: &[Asked], warnings: &[Warning]) -> Vec<Piece> {
    let places = requirements
        .iter()
        .map(|asked| &asked.requirement.place)
        .chain(warnings.iter().map(|warning| &warning.place));
    let mut ends: Vec<usize> = places
        .flat_map(|place| [place.start, place.end])
        .chain([0, posting.len()])
        .collect();
    ends.sort_unstable();
    ends.dedup();
    ends.windows(2)
        .map(|pair| Piece {
            text: posting[pair[0]..pair[1]].to_owned(),
            requirements: requirements
                .iter()
                .filter(|asked| {
                    asked.requirement.place.start <= pair[0]
                        && asked.requirement.place.end >= pair[1]
                })
                .map(|asked| asked.id.clone())
                .collect(),
            warnings: warnings
                .iter()
                .filter(|warning| warning.place.start <= pair[0] && warning.place.end >= pair[1])
                .map(|warning| warning.sign)
                .collect(),
        })
        .collect()
}

/// The other saved jobs that the person should think of before they apply. Nothing of it stops them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct OtherJobs {
    /// They have the same title and company.
    pub alike: Vec<Id>,
    /// The person applied to them, and they are other jobs of the same company. The last one that was sent is first.
    pub applied: Vec<Id>,
    /// How many applications the person has at the company with this one, when they are many.
    pub at_once: Option<usize>,
}

/// From this number on, a company gets many applications of one person at the same time.
const MANY_AT_ONCE: usize = 3;

impl OtherJobs {
    /// `listed` has all saved jobs. A company that is not known has no other jobs.
    fn of(saved: &SavedJob, listed: &[ListedJob]) -> Self {
        let About { title, company, .. } = &saved.job.about;
        if company.is_empty() {
            return Self::default();
        }
        let others = listed
            .iter()
            .filter(|other| other.id != saved.id && is_same(company, &other.about.company));
        let mut view = Self::default();
        let mut applied = Vec::new();
        let mut open = 1;
        for other in others {
            if other.life.closed.is_none() && other.life.stage != Stage::Saved {
                open += 1;
            }
            if !title.is_empty() && is_same(title, &other.about.title) {
                view.alike.push(other.id.clone());
            } else if let Some(sending) = other.life.sending() {
                applied.push((sending.on, other.id.clone()));
            }
        }
        applied.sort_by_key(|&(on, _)| Reverse(on));
        view.applied = applied.into_iter().map(|(_, id)| id).collect();
        view.at_once =
            Some(open).filter(|&open| open >= MANY_AT_ONCE && saved.life.closed.is_none());
        view
    }
}

/// Whether two jobs with the same posting are one. A chain can use one text for the same work in two cities, and then
/// each page has its address and its fields.
fn is_one_job(saved: &About, found: &About) -> bool {
    let fields =
        |about: &About| [&about.title, &about.company, &about.place].map(|text| comparable(text));
    [saved, found].iter().any(|about| about.address.is_empty())
        || is_same_job(&saved.address, &found.address)
        || fields(saved) == fields(found)
}

/// Whether a page shows a job that is saved with another text. Sites correct their postings, and a page can have a
/// number that changes, such as how many people applied.
fn is_same_page(saved: &About, found: &About) -> bool {
    let is_same = |one: &str, other: &str| comparable(one) == comparable(other);
    !found.title.is_empty()
        && is_same_job(&saved.address, &found.address)
        && is_same(&saved.title, &found.title)
        && is_same(&saved.place, &found.place)
}

/// What answers a requirement of a job now, as the person sees it: their own answers, or what the app proposes.
fn answers_now(profile: &Profile, posting: &str) -> impl Fn(&Job, &Id) -> BTreeSet<Id> {
    let confirmed = profile.confirmed();
    move |job, id| {
        let mut asked = job.requirements.clone();
        asked.retain(|asked| asked.id == *id);
        cover(&confirmed, posting, &asked)
            .into_iter()
            .flat_map(|coverage| coverage.facts)
            .collect()
    }
}

impl App {
    fn day(&self, time: Timestamp) -> Date {
        time.to_zoned_datetime(self.now().time_zone().clone())
            .date()
    }

    pub(crate) fn row(&self, listed: ListedJob, is_waiting: bool, interval: Interval) -> JobRow {
        let life = &listed.life;
        JobRow {
            added: self.day(listed.added),
            state: life.shown(is_waiting),
            can: life.can(),
            failed: match life.stage {
                Stage::Prepared { failed } => failed,
                _ => None,
            },
            sent: life.sending().map(|sending| sending.on),
            next: listed.reminder.day(life, interval),
            closed: life.closed,
            id: listed.id,
            opening: listed.opening,
            about: listed.about,
        }
    }

    /// The rows of the list.
    pub(crate) async fn rows(
        &self,
        session: &Session,
        listed: Vec<ListedJob>,
    ) -> Result<Vec<JobRow>, AppError> {
        let waiting = self.waiting_jobs(&self.answering(session)).await?;
        Ok(listed
            .into_iter()
            .map(|job| {
                let is_waiting = waiting.contains(&job.id);
                self.row(job, is_waiting, session.interval)
            })
            .collect())
    }

    /// `listed` has all saved jobs. The caller reads them before it stores something, so nothing can fail after that.
    fn job_view(&self, session: &Session, saved: &SavedJob, listed: &[ListedJob]) -> JobView {
        let about = &saved.job.about;
        let warnings = warnings(&saved.posting);
        JobView {
            others: OtherJobs::of(saved, listed),
            row: self.row_of(&self.answering(session), saved),
            requirements: saved
                .job
                .requirements
                .iter()
                .map(|asked| AskedView {
                    id: asked.id.clone(),
                    text: asked.requirement.words(&saved.posting).to_owned(),
                    condition: asked.requirement.condition,
                    weight: asked.requirement.weight,
                    relevant: asked.relevant,
                    is_confirmed: asked.is_confirmed,
                })
                .collect(),
            pieces: pieces(&saved.posting, &saved.job.requirements, &warnings),
            warnings: warnings
                .into_iter()
                .map(|warning| WarningView {
                    sign: warning.sign,
                    text: saved.posting[warning.place].to_owned(),
                })
                .collect(),
            region: region(about, &saved.posting),
            lines: offered(&saved.posting),
            addresses: addresses(&saved.posting),
            steps: session.steps(),
        }
    }

    pub(crate) async fn saved_job(&self, id: &str) -> Result<SavedJob, AppError> {
        self.store
            .job(id)
            .await?
            .ok_or_else(|| AppError::NoJob(id.to_owned()))
    }

    /// All jobs, for the list.
    ///
    /// # Errors
    ///
    /// Fails if the jobs cannot be read.
    pub async fn jobs(&self) -> Result<JobsView, AppError> {
        let session = self.session.lock().await;
        let jobs = self.store.jobs().await?;
        Ok(JobsView {
            jobs: self.rows(&session, jobs).await?,
            steps: session.steps(),
        })
    }

    /// One job.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or cannot be read.
    pub async fn job(&self, id: &str) -> Result<JobView, AppError> {
        let session = self.session.lock().await;
        let saved = self.saved_job(id).await?;
        let listed = self.store.jobs().await?;
        Ok(self.job_view(&session, &saved, &listed))
    }

    /// Opens the page or the email address where the person applies to a job, with a program of the system.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or has no address, or if the system cannot open it.
    pub async fn open_address(&self, id: &str) -> Result<(), AppError> {
        let saved = self.saved_job(id).await?;
        // Stored data can come from somebody else.
        let address = address(&saved.job.about.address).ok_or(ChangeError::Unfit)?;
        self.opener.open(&Target::Address(address)).await
    }

    /// Saves the text of a posting and reads what it says. The same text again changes nothing. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the text cannot be a posting or the job cannot be stored.
    pub async fn add_job(&self, text: &str) -> Result<AddedJob, AppError> {
        self.add_with(text, Vec::new()).await
    }

    /// [`App::add_job`], with fields that the text does not say or says worse. One that is not possible is left out.
    /// With them, the same text can be the posting of another job, and another text the posting of a job that is not
    /// closed.
    pub(crate) async fn add_with(
        &self,
        text: &str,
        fields: Vec<JobChange>,
    ) -> Result<AddedJob, AppError> {
        let posting = posting(text)?;
        let is_only_text = fields.is_empty();
        let now = self.now();
        let today = now.date();
        // A long text takes a moment, so it happens before the others have to wait.
        let (posting, job) = spawn(move || {
            let mut job = Job::read(&posting, today);
            for field in fields {
                if let Ok(next) = job.changed(&posting, &[field], |_, _| BTreeSet::new()) {
                    job = next;
                }
            }
            Ok::<_, AppError>((posting, job))
        })
        .await?;
        let mut session = self.session.lock().await;
        let listed = self.store.jobs().await?;
        let alike = self.store.jobs_with_posting(&posting).await?;
        let known = alike.iter().find(|id| {
            let one = listed.iter().find(|one| one.id == **id);
            is_only_text || one.is_some_and(|one| is_one_job(&one.about, &job.about))
        });
        let on_page = || {
            let mut open = listed.iter().filter(|one| one.life.closed.is_none());
            open.find(|one| is_same_page(&one.about, &job.about))
                .map(|one| &one.id)
        };
        let known = known.or_else(|| (!is_only_text).then(on_page).flatten());
        if let Some(id) = known {
            let saved = self.saved_job(id).await?;
            return Ok(AddedJob {
                view: self.job_view(&session, &saved, &listed),
                is_new: false,
            });
        }
        let saved = SavedJob {
            id: new_id('j')?,
            added: now.timestamp(),
            opening: first_lines(&posting)
                .into_iter()
                .next()
                .unwrap_or_default()
                .into(),
            job,
            posting: posting.into(),
            life: Life::default(),
            reminder: Reminder::default(),
            journal: Journal::default(),
            files: None,
            form: Form::default(),
            letter: Letter::default(),
        };
        self.store.write(&[Write::Job(&saved)]).await?;
        session.remember(Step::job(&saved.id, None), None);
        Ok(AddedJob {
            view: self.job_view(&session, &saved, &listed),
            is_new: true,
        })
    }

    /// Corrects a job and stores it. All changes happen or none, and they are one step of undo. `writing` names the
    /// field where the person writes, as in [`App::change`].
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, a change is not possible or the job cannot be stored. It is then as before.
    pub async fn change_job(
        &self,
        id: &str,
        changes: &[JobChange],
        writing: Option<&str>,
    ) -> Result<JobView, AppError> {
        let mut session = self.session.lock().await;
        let mut saved = self.saved_job(id).await?;
        let listed = self.store.jobs().await?;
        self.change_job_now(&mut session, &mut saved, changes, writing)
            .await?;
        Ok(self.job_view(&session, &saved, &listed))
    }

    /// Changes a job that was read with this session.
    pub(crate) async fn change_job_now(
        &self,
        session: &mut Session,
        saved: &mut SavedJob,
        changes: &[JobChange],
        writing: Option<&str>,
    ) -> Result<(), AppError> {
        let next = saved.job.changed(
            &saved.posting,
            changes,
            answers_now(&session.profile.profile, &saved.posting),
        )?;
        if next != saved.job {
            let last = saved.clone();
            saved.job = next;
            self.store.write(&[Write::Job(saved)]).await?;
            let id = saved.id.clone();
            session.remember(Step::job(&id, Some(last)), writing);
        }
        Ok(())
    }

    /// Writes a new fact as the answer to a requirement: it goes in the profile, answers the requirement and stays in the
    /// CV of this job. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the job or the requirement does not exist, the fact is not possible or something cannot be stored.
    /// Everything is then as before.
    pub async fn answer(&self, id: &str, new: NewAnswer) -> Result<Moved, AppError> {
        let mut session = self.session.lock().await;
        let mut saved = self.saved_job(id).await?;
        let add = Change::AddFact {
            id: new.id.clone(),
            entry: new.entry,
            fact: new.fact,
            language: new.language,
            text: new.text,
            at: usize::MAX,
        };
        let next = session.profile.changed(&[add])?;
        // A document has nothing of a job that is still a draft.
        if next.profile.confirmed().fact(&new.id).is_none() {
            return Err(ChangeError::Unfit.into());
        }
        let changes = [
            JobChange::AddAnswer {
                id: new.requirement,
                answer: new.id.clone(),
            },
            JobChange::Decide {
                id: new.id,
                decision: Decision::Keep,
            },
        ];
        let last = saved.clone();
        let answers = answers_now(&session.profile.profile, &saved.posting);
        saved.job = saved.job.changed(&saved.posting, &changes, answers)?;
        self.store
            .write(&[Write::Dossier(&next), Write::Job(&saved)])
            .await?;
        let before = std::mem::replace(&mut session.profile, Arc::new(next));
        let step = Step {
            profile: Some(before),
            ..Step::job(id, Some(last))
        };
        session.remember(step, None);
        Ok(Moved {
            view: ProfileView::of(&session),
            job: Some(saved.id),
            applications: Vec::new(),
            library: false,
            companies: false,
        })
    }

    /// Deletes a job with its posting. It is one step of undo, so it can come back until the app closes.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or cannot be deleted.
    pub async fn remove_job(&self, id: &str) -> Result<JobsView, AppError> {
        let mut session = self.session.lock().await;
        let saved = self.saved_job(id).await?;
        let mut listed = self.store.jobs().await?;
        self.store.write(&[Write::NoJob(&saved.id)]).await?;
        session.remember(Step::job(id, Some(saved)), None);
        listed.retain(|job| job.id != id);
        Ok(JobsView {
            jobs: self.rows(&session, listed).await?,
            steps: session.steps(),
        })
    }
}

#[cfg(test)]
mod tests {
    use lg_core::change::Change;
    use lg_core::dossier::Detail;
    use lg_core::life::Outcome;
    use lg_jobs::job::{Field, PostingError};

    use super::*;
    use crate::{Happened, Opener};

    const COOK: &str = "Cocinera de línea\nEmpresa: Casa Nube 👩‍🍳\n\nRequisitos:\n- 2 años de experiencia en cocina\n- Inglés básico\n";
    const WAITER: &str =
        "Mesero\nEmpresa: Hotel Mirador\n\nRequisitos:\n- Experiencia en servicio\n";

    async fn app() -> App {
        App::temporary(None).await.expect("an app").at(
            "2026-03-10T23:30:00-06:00[America/Mexico_City]"
                .parse()
                .expect("a time"),
        )
    }

    fn write(field: Field, text: &str) -> [JobChange; 1] {
        [JobChange::Write {
            field,
            text: text.to_owned(),
        }]
    }

    async fn titles(app: &App) -> Vec<String> {
        let view = app.jobs().await.expect("the jobs");
        view.jobs.into_iter().map(|row| row.about.title).collect()
    }

    #[tokio::test]
    async fn a_pasted_posting_becomes_a_job_with_marks_in_its_text() {
        let app = app().await;
        let added = app.add_job(COOK).await.expect("a job");
        assert!(added.is_new);
        let view = added.view;
        assert_eq!(view.row.added.to_string(), "2026-03-10");
        assert_eq!(view.row.opening, "Cocinera de línea");
        assert_eq!(view.row.about.company, "Casa Nube");
        let text: String = view
            .pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect();
        assert_eq!(text, posting(COOK).expect("a posting"));
        for asked in &view.requirements {
            assert!(
                view.pieces
                    .iter()
                    .any(|piece| piece.requirements.contains(&asked.id)),
                "{} has no words",
                asked.id
            );
        }
        assert_eq!(app.job(&view.row.id).await.expect("the job"), view);
    }

    #[tokio::test]
    async fn a_warning_keeps_its_words_whatever_the_person_says_about_the_requirement() {
        let app = app().await;
        let text = "Cajera\nTienda Sol\nMérida, Yucatán, México\n\nRequisitos:\n- Edad de 18 a 28 años\n- \
            Pagar $350 por tu examen médico";
        let view = app.add_job(text).await.expect("a job").view;
        let signs = |view: &JobView| -> Vec<Sign> {
            view.warnings.iter().map(|warning| warning.sign).collect()
        };
        assert_eq!(signs(&view), [Sign::Age, Sign::Fee]);
        assert_eq!(view.region, Some(Region::Mexico));
        for warning in &view.warnings {
            let words: String = view
                .pieces
                .iter()
                .filter(|piece| piece.warnings.contains(&warning.sign))
                .map(|piece| piece.text.as_str())
                .collect();
            assert_eq!(words, warning.text);
        }
        let ignored: Vec<JobChange> = view
            .requirements
            .iter()
            .map(|asked| JobChange::Count {
                id: asked.id.clone(),
                relevant: false,
            })
            .collect();
        assert!(!ignored.is_empty());
        app.change_job(&view.row.id, &ignored, None)
            .await
            .expect("a change");
        let after = app.job(&view.row.id).await.expect("the job");
        assert_eq!(after.warnings, view.warnings);
    }

    #[tokio::test]
    async fn the_same_posting_opens_the_job_that_has_it() {
        let app = app().await;
        let first = app.add_job(COOK).await.expect("a job").view;
        app.change_job(&first.row.id, &write(Field::Title, "Cocinera"), None)
            .await
            .expect("a change");
        // A copy from another program has other line ends and spaces.
        let copy = COOK.replace('\n', "\r\n");
        let again = app.add_job(&copy).await.expect("the job");
        assert!(!again.is_new);
        assert_eq!(again.view.row.id, first.row.id);
        assert_eq!(again.view.row.about.title, "Cocinera");
        assert_eq!(titles(&app).await, ["Cocinera"]);
    }

    #[tokio::test]
    async fn another_posting_of_the_same_job_is_only_pointed_out() {
        let app = app().await;
        let first = app.add_job(COOK).await.expect("a job").view.row.id;
        let second = app.add_job(WAITER).await.expect("a job").view.row.id;
        for id in [&first, &second] {
            app.change_job(id, &write(Field::Title, "Cocinera"), None)
                .await
                .expect("a change");
        }
        assert!(
            app.job(&first)
                .await
                .expect("a job")
                .others
                .alike
                .is_empty()
        );
        let view = app
            .change_job(&second, &write(Field::Company, "casa nube"), None)
            .await
            .expect("a change");
        assert_eq!(view.others.alike, [first]);
    }

    #[tokio::test]
    async fn former_and_many_applications_to_a_company_are_pointed_out() {
        let app = app().await;
        let mut ids = Vec::new();
        for title in ["Mesero", "Cocinero", "Barista", "Cajero"] {
            let posting = WAITER.replace("Mesero", title);
            ids.push(app.add_job(&posting).await.expect("a job").view.row.id);
        }
        let others = |id: &Id| {
            let (app, id) = (app.clone(), id.clone());
            async move { app.job(&id).await.expect("a job").others }
        };
        // Saved jobs are not applications.
        assert_eq!(others(&ids[0]).await, OtherJobs::default());

        app.happen(&ids[1..2], Happened::Send { on: None })
            .await
            .expect("it was sent");
        let view = others(&ids[0]).await;
        assert_eq!((view.applied, view.at_once), (vec![ids[1].clone()], None));

        app.happen(&ids[2..3], Happened::Send { on: None })
            .await
            .expect("it was sent");
        assert_eq!(others(&ids[0]).await.at_once, Some(3));

        // An application that ended is a former one, and not one of the many.
        let end = Happened::Close {
            outcome: Outcome::Rejected,
            on: None,
        };
        app.happen(&ids[1..2], end).await.expect("it ended");
        let view = others(&ids[0]).await;
        assert_eq!((view.applied.len(), view.at_once), (2, None));

        // A company that is not known has no other jobs.
        app.change_job(&ids[0], &write(Field::Company, ""), None)
            .await
            .expect("a change");
        assert_eq!(others(&ids[0]).await, OtherJobs::default());
    }

    #[tokio::test]
    async fn a_text_that_is_not_a_posting_is_refused() {
        let app = app().await;
        for (text, expected) in [
            (" \n -- \u{200b}".to_owned(), PostingError::Empty),
            ("palabra ".repeat(20_000), PostingError::TooLong),
        ] {
            let error = app.add_job(&text).await.expect_err("a refusal");
            assert!(
                matches!(&error, AppError::Posting(found) if *found == expected),
                "{error}"
            );
        }
        let view = app.jobs().await.expect("the jobs");
        assert!(view.jobs.is_empty() && !view.steps.can_undo);
        assert!(matches!(
            app.job("j1").await.expect_err("no job"),
            AppError::NoJob(_)
        ));
    }

    #[tokio::test]
    async fn one_history_has_the_steps_of_the_profile_and_of_the_jobs() {
        let app = app().await;
        let cook = app.add_job(COOK).await.expect("a job").view;
        let name = Change::WriteDetail {
            detail: Detail::Name,
            text: "Lucía Ferrer".to_owned(),
        };
        app.change(&[name], None).await.expect("a change");
        let changed = app
            .change_job(&cook.row.id, &write(Field::Place, "Puebla"), None)
            .await
            .expect("a change");
        app.remove_job(&cook.row.id).await.expect("a removal");
        assert!(titles(&app).await.is_empty());

        let moved = app.undo().await.expect("the job is back");
        assert_eq!(moved.job.as_ref(), Some(&cook.row.id));
        let back = app.job(&cook.row.id).await.expect("the job");
        assert_eq!((&back.row, &back.pieces), (&changed.row, &changed.pieces));
        app.undo().await.expect("the place is empty again");
        assert_eq!(
            app.job(&cook.row.id).await.expect("the job").row.about,
            cook.row.about
        );
        let moved = app.undo().await.expect("the name is empty again");
        assert_eq!(moved.job, None);
        assert_eq!(moved.view.dossier.profile.person.name, "");
        let moved = app.undo().await.expect("no job");
        assert!(!moved.view.steps.can_undo);
        assert!(titles(&app).await.is_empty());

        for _ in 0..3 {
            app.redo().await.expect("a redo");
        }
        let again = app.job(&cook.row.id).await.expect("the job");
        assert_eq!((&again.row, &again.pieces), (&changed.row, &changed.pieces));
        assert_eq!(
            app.profile().await.dossier.profile.person.name,
            "Lucía Ferrer"
        );
        app.redo().await.expect("the removal");
        assert!(titles(&app).await.is_empty());
        assert!(!app.profile().await.steps.can_redo);
    }

    #[tokio::test]
    async fn writing_in_the_same_field_of_two_jobs_is_two_steps() {
        let app = app().await;
        let first = app.add_job(COOK).await.expect("a job").view.row.id;
        let second = app.add_job(WAITER).await.expect("a job").view.row.id;
        for (id, text) in [(&first, "Pue"), (&first, "Puebla"), (&second, "León")] {
            app.change_job(id, &write(Field::Place, text), Some("place"))
                .await
                .expect("a change");
        }
        let place = async |id| app.job(id).await.expect("a job").row.about.place;
        app.undo().await.expect("an undo");
        assert_eq!(
            (place(&first).await, place(&second).await),
            ("Puebla".to_owned(), String::new())
        );
        app.undo().await.expect("an undo");
        assert_eq!(place(&first).await, "");
    }

    #[tokio::test]
    async fn the_jobs_are_the_same_after_the_app_opens_again() {
        let folder = tempfile::tempdir().expect("a folder");
        let app = App::open(folder.path()).await.expect("a new app");
        let id = app.add_job(COOK).await.expect("a job").view.row.id;
        app.add_job(WAITER).await.expect("a job");
        app.change_job(&id, &write(Field::Place, "Puebla"), None)
            .await
            .expect("a change");
        let jobs = app.jobs().await.expect("the jobs").jobs;
        let last = app.job(&id).await.expect("the job");
        // The app ends without a goodbye, as in a crash.
        drop(app);
        let again = App::open(folder.path()).await.expect("the same folder");
        assert_eq!(again.jobs().await.expect("the jobs").jobs, jobs);
        let read = again.job(&id).await.expect("the job");
        assert_eq!(
            (read.row, read.requirements, read.pieces),
            (last.row, last.requirements, last.pieces)
        );
    }

    #[tokio::test]
    async fn the_app_opens_only_the_address_of_the_job() {
        let opened = Arc::new(std::sync::Mutex::new(Vec::new()));
        let record = Arc::clone(&opened);
        let app = app().await.opening_with(Opener::with(move |target| {
            record.lock().expect("the list").push(target.clone());
            Ok(None)
        }));
        let posting = format!("{COOK}\nCV a empleos@casanube.example.mx o en casanube.example.mx");
        let job = app.add_job(&posting).await.expect("a job").view;
        assert_eq!(job.addresses[0], "mailto:empleos@casanube.example.mx");
        let id = &job.row.id;
        // An address in the text is only an offer.
        assert!(app.open_address(id).await.is_err());
        let text = job.addresses[0].clone();
        app.change_job(id, &[JobChange::WriteAddress { text }], None)
            .await
            .expect("an address");
        app.open_address(id).await.expect("a program");
        let wanted = Target::Address(job.addresses[0].clone());
        assert_eq!(*opened.lock().expect("the list"), [wanted]);
    }
}
