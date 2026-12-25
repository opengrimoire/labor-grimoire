//! The forms of the applications and the answers that the person saved.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use jiff::civil::Date;
use lg_core::change::ChangeError;
use lg_core::country;
use lg_core::language::{Language, Words};
use lg_core::letter::{Letter, Paragraph, Place};
use lg_core::profile::{Confirmed, Id};
use lg_forms::answer::{AnswerError, Library, Saved, Value, Written};
use lg_forms::form::{Answers, Asked, Form, Given, Source, same_question};
use lg_forms::greenhouse;
use lg_forms::kind::{Asks, Kind, Question, Reuse};
use lg_forms::plan::{Field, From, Proposal, Scope, Sources, State, part_of, plan};
use lg_jobs::job::{About, Asked as AskedFor};
use lg_jobs::plan::Plan;
use lg_jobs::warning::{Region, region};
use lg_store::{PreparedJob, SavedJob, Write};
use serde::{Deserialize, Serialize};

use crate::letter::{Progress, written};
use crate::session::{JobStep, Session, Step, Steps};
use crate::{App, AppError, JobRow, Rows, new_id};

/// The form of one application as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SheetView {
    /// The job.
    pub row: JobRow,
    /// Where the questions come from.
    pub source: Source,
    /// The language of the form.
    pub language: Language,
    /// The country of the job, when somebody knows it.
    pub country: Option<String>,
    /// The person chose the country. Otherwise the posting says it.
    pub is_country_chosen: bool,
    /// The questions with their answers.
    pub fields: Vec<Field>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

/// One question in the form of one job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// The job.
    pub job: Id,
    /// The key of the question.
    pub key: String,
}

/// What the person does with a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    /// They answer it.
    Write {
        /// The answer.
        value: Value,
        /// It is only for this application, so the library does not get it.
        here: bool,
    },
    /// The proposal of the app is right.
    Accept,
    /// They take their answer back.
    Clear,
}

/// A question that some applications wait for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Waiting {
    /// The question. When several forms ask it, this is the one of the first job.
    pub field: Field,
    /// The language of the form.
    pub language: Language,
    /// Everywhere that one answer goes.
    pub targets: Vec<Target>,
}

/// The questions that the applications wait for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WaitingView {
    /// The one that most applications ask is first.
    pub questions: Vec<Waiting>,
    /// The jobs whose letter the person has to finish.
    pub letters: Vec<Id>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

/// A saved answer as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SavedAnswer {
    /// The answer.
    #[serde(flatten)]
    pub saved: Saved,
    /// The answer as a text.
    pub text: String,
}

/// A question that most forms have, and that has no saved answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// Its name.
    pub key: String,
    /// The question.
    pub question: Question,
    /// What it asks.
    pub kind: Kind,
    /// The country that the answer is for.
    pub country: Option<String>,
}

/// All saved answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LibraryView {
    /// The newest one is first.
    pub answers: Vec<SavedAnswer>,
    /// What the person can answer before a form asks it.
    pub offers: Vec<Offer>,
    /// The paragraphs for letters. The newest one is first.
    pub paragraphs: Vec<Paragraph>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

/// A change of the saved answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum LibraryChange {
    /// Corrects an answer. Each application that uses it gets the new one.
    Write {
        /// Its name.
        id: Id,
        /// The new answer.
        value: Value,
    },
    /// Answers one of the offers.
    Add {
        /// The key of the offer.
        key: String,
        /// The answer.
        value: Value,
    },
    /// Keeps a new paragraph for letters.
    AddParagraph {
        /// Where it goes.
        place: Place,
        /// The language of the words.
        language: Language,
        /// The words.
        text: String,
    },
    /// Corrects a paragraph in one language. Each letter that uses it gets the new words. Without words in any language
    /// it is forgotten.
    WriteParagraph {
        /// Its name.
        id: Id,
        /// The language of the words.
        language: Language,
        /// The words.
        text: String,
    },
    /// Forgets an answer or a paragraph.
    Remove {
        /// Its name.
        id: Id,
    },
}

/// The questions of a form, as something outside of the app sends them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum FormData {
    /// The public data of a job of Greenhouse.
    Greenhouse {
        /// The JSON text.
        json: String,
    },
    /// What a page shows.
    Page {
        /// The questions.
        questions: Vec<Question>,
    },
}

/// The parts of a saved job that decide its form and its letter.
#[derive(Clone, Copy)]
pub(crate) struct Application<'a> {
    pub(crate) about: &'a About,
    pub(crate) posting: &'a str,
    /// A job of the list has none here, because only a new proposal needs them.
    pub(crate) requirements: &'a [AskedFor],
    plan: &'a Plan,
    pub(crate) form: &'a Form,
    pub(crate) letter: &'a Letter,
}

impl<'a> std::convert::From<&'a SavedJob> for Application<'a> {
    fn from(saved: &'a SavedJob) -> Self {
        Self {
            about: &saved.job.about,
            posting: &saved.posting,
            requirements: &saved.job.requirements,
            plan: &saved.job.plan,
            form: &saved.form,
            letter: &saved.letter,
        }
    }
}

impl<'a> std::convert::From<&'a PreparedJob> for Application<'a> {
    fn from(job: &'a PreparedJob) -> Self {
        Self {
            about: &job.about,
            posting: &job.posting,
            requirements: &[],
            plan: &job.plan,
            form: &job.form,
            letter: &job.letter,
        }
    }
}

impl Application<'_> {
    /// The language of the documents.
    pub(crate) fn language(&self) -> Language {
        self.plan.language.unwrap_or(self.about.language)
    }

    /// The country that the person chose, or the only one that the place of the job names, or the one that the posting
    /// leaves no doubt about.
    fn country(&self) -> Option<&str> {
        let chosen = self.form.answers.country.as_deref();
        let named = country::named_in(&self.about.place);
        let named = named.first().copied().filter(|_| named.len() == 1);
        chosen
            .or(named)
            .or_else(|| region(self.about, self.posting).map(Region::country))
    }
}

/// What decides the answers of every form, taken at one moment.
pub(crate) struct Answering {
    pub(crate) profile: Confirmed,
    pub(crate) library: Arc<Library>,
    pub(crate) today: Date,
}

impl Answering {
    fn plan(&self, application: &Application<'_>, letter: &Progress) -> Vec<Field> {
        let letter = letter.text();
        let sources = Sources {
            profile: &self.profile,
            library: &self.library,
            country: application.country(),
            language: application.about.language,
            today: self.today,
            letter: letter.as_deref(),
        };
        plan(application.form, &sources)
    }

    pub(crate) fn fields(&self, application: &Application<'_>) -> Vec<Field> {
        self.plan(application, &self.letter(application))
    }

    /// Whether the person has to do something before the application can go out.
    fn is_waiting(&self, application: &Application<'_>) -> bool {
        let letter = self.letter(application);
        letter == Progress::Unfinished
            || self
                .plan(application, &letter)
                .iter()
                .any(Field::is_waiting)
    }

    /// Does what the person says about one question. The answer has to be ready after that, so an answer that the form
    /// cannot take is refused.
    fn reply(
        &mut self,
        saved: &mut SavedJob,
        key: &str,
        reply: &Reply,
        id: Id,
    ) -> Result<(), AppError> {
        let field = self.field(saved, key)?;
        let given = match reply {
            Reply::Clear => {
                saved.form.answers.given.remove(key);
                return Ok(());
            }
            Reply::Write { value, here } => {
                value.check()?;
                self.given(&field, value.clone(), *here, id)?
            }
            Reply::Accept => match field.state {
                State::Ready { .. } => return Ok(()),
                State::Look { ref proposal } => match &proposal.from {
                    From::Library { id, .. } => Given::Library { id: id.clone() },
                    _ => {
                        let value =
                            value_of(proposal, &field.asked.question).ok_or(AnswerError::Unfit)?;
                        self.given(&field, value, false, id)?
                    }
                },
                State::Yours { .. } => return Err(AnswerError::Yours.into()),
                State::Open { .. } | State::Unknown => return Err(AnswerError::Unfit.into()),
            },
        };
        saved.form.answers.given.insert(key.to_owned(), given);
        match self.field(saved, key)?.state {
            State::Ready { .. } => Ok(()),
            State::Yours { .. } => Err(AnswerError::Yours.into()),
            _ => Err(AnswerError::Unfit.into()),
        }
    }

    fn field(&self, saved: &SavedJob, key: &str) -> Result<Field, AppError> {
        self.fields(&Application::from(saved))
            .into_iter()
            .find(|field| field.asked.key == key)
            .ok_or_else(|| ChangeError::Unknown(key.to_owned()).into())
    }

    /// Puts an answer in the library when other forms can use it, or else only in this form.
    fn given(
        &mut self,
        field: &Field,
        value: Value,
        here: bool,
        id: Id,
    ) -> Result<Given, AnswerError> {
        if let Asks::Yours(_) = field.asked.asks {
            return Err(AnswerError::Yours);
        }
        // The documents have pages of their own.
        if let Asks::Known(Kind::CvFile | Kind::LetterFile) = field.asked.asks {
            return Err(AnswerError::Unfit);
        }
        let shared = shared(field).filter(|_| !here);
        let Some((kind, country)) = shared else {
            return Ok(Given::Here { value });
        };
        let id = Arc::make_mut(&mut self.library).keep(Saved {
            id,
            kind,
            country: country.map(str::to_owned),
            question: field.asked.question.clone(),
            value,
            on: self.today,
            part_of: part_of(kind, &self.profile),
        })?;
        Ok(Given::Library { id })
    }

    /// The usual questions that the person can answer without a form, and did not answer yet.
    fn offers(&self, language: Language) -> Vec<Offer> {
        let home = Some(self.profile.person.country.as_str()).filter(|code| !code.is_empty());
        Form::default()
            .asked(language, None)
            .into_iter()
            .filter_map(
                |Asked {
                     key,
                     question,
                     asks,
                 }| {
                    let Asks::Known(kind) = asks else {
                        return None;
                    };
                    let scope = Scope::of(kind, &question, home);
                    let country = scope.country()?;
                    let is_offer = kind.is_shared()
                        && kind.reuse() == Reuse::Proposes
                        && self.library.others(kind, country).next().is_none();
                    is_offer.then(|| Offer {
                        key,
                        kind,
                        country: country.map(str::to_owned),
                        question,
                    })
                },
            )
            .collect()
    }

    fn change(
        &mut self,
        change: LibraryChange,
        language: Language,
        id: Id,
    ) -> Result<(), AppError> {
        let saved = match change {
            LibraryChange::Remove { id } => {
                if !Arc::make_mut(&mut self.library).forget(&id) {
                    return Err(ChangeError::Unknown(id).into());
                }
                return Ok(());
            }
            LibraryChange::AddParagraph {
                place,
                language,
                text,
            } => {
                Arc::make_mut(&mut self.library).keep_paragraph(Paragraph {
                    id,
                    place,
                    words: Words::one(language, written(&text)?),
                    on: self.today,
                })?;
                return Ok(());
            }
            LibraryChange::WriteParagraph { id, language, text } => {
                let mut paragraph = self
                    .library
                    .paragraph(&id)
                    .cloned()
                    .ok_or_else(|| ChangeError::Unknown(id.clone()))?;
                paragraph.words.set(language, written(&text)?);
                paragraph.on = self.today;
                let library = Arc::make_mut(&mut self.library);
                if paragraph.words.is_empty() {
                    library.forget(&id);
                } else {
                    library.keep_paragraph(paragraph)?;
                }
                return Ok(());
            }
            LibraryChange::Write { id, value } => {
                let old = self.library.get(&id).cloned();
                let old = old.ok_or(ChangeError::Unknown(id))?;
                Saved { value, ..old }
            }
            LibraryChange::Add { key, value } => {
                let mut offers = self.offers(language).into_iter();
                let offer = offers.find(|offer| offer.key == key);
                let offer = offer.ok_or(ChangeError::Unknown(key))?;
                Saved {
                    id,
                    kind: offer.kind,
                    country: offer.country,
                    question: offer.question,
                    value,
                    on: self.today,
                    part_of: None,
                }
            }
        };
        saved.value.check()?;
        if saved.value.write(&saved.question, language).is_none() {
            return Err(AnswerError::Unfit.into());
        }
        let saved = Saved {
            on: self.today,
            part_of: part_of(saved.kind, &self.profile),
            ..saved
        };
        Arc::make_mut(&mut self.library).keep(saved)?;
        Ok(())
    }
}

/// The kind and the country under which the library keeps the answer, when other forms can use it.
fn shared(field: &Field) -> Option<(Kind, Option<&str>)> {
    match field.asked.asks {
        Asks::Known(kind) if kind.is_shared() => Some((kind, field.scope.country()?)),
        _ => None,
    }
}

/// The answer that a proposal stands for, for a form that has the same question again.
fn value_of(proposal: &Proposal, question: &Question) -> Option<Value> {
    match &proposal.written {
        Written::Text { text } => Some(Value::Text { text: text.clone() }),
        Written::Options { options } => Some(Value::Options {
            options: options
                .iter()
                .map(|&place| question.options.get(place).cloned())
                .collect::<Option<_>>()?,
        }),
        Written::Checked { checked } => Some(Value::Checked { checked: *checked }),
        Written::Cv | Written::Letter => None,
    }
}

impl App {
    pub(crate) fn answering(&self, session: &Session) -> Answering {
        Answering {
            profile: session.profile.profile.confirmed(),
            library: Arc::clone(&session.library),
            today: self.now().date(),
        }
    }

    /// The row of one job.
    pub(crate) fn row_of(&self, answering: &Answering, saved: &SavedJob) -> JobRow {
        let is_waiting =
            saved.life.is_prepared() && answering.is_waiting(&Application::from(saved));
        self.row(saved.listed(), is_waiting)
    }

    fn sheet_view(&self, session: &Session, saved: &SavedJob) -> SheetView {
        let answering = self.answering(session);

        let application = Application::from(saved);
        SheetView {
            row: self.row_of(&answering, saved),
            source: saved.form.source,
            language: saved.job.about.language,
            fields: answering.fields(&application),
            country: application.country().map(str::to_owned),
            is_country_chosen: saved.form.answers.country.is_some(),
            steps: session.steps(),
        }
    }

    /// The form of an application, with what the app knows about each question.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or cannot be read.
    pub async fn sheet(&self, id: &str) -> Result<SheetView, AppError> {
        let session = self.session.lock().await;
        let saved = self.saved_job(id).await?;
        Ok(self.sheet_view(&session, &saved))
    }

    /// Does the same with some questions of some applications. It is one step of undo. `writing` names the field where
    /// the person writes, as in [`App::change`].
    ///
    /// # Errors
    ///
    /// Fails if a job or a question does not exist, the answer does not fit a question, only the person answers it on
    /// the page, or something cannot be stored. Everything is then as before.
    pub async fn reply(
        &self,
        targets: &[Target],
        reply: &Reply,
        writing: Option<&str>,
    ) -> Result<Rows, AppError> {
        let mut session = self.session.lock().await;
        let mut answering = self.answering(&session);
        let mut keys: BTreeMap<&Id, Vec<&str>> = BTreeMap::new();
        for target in targets {
            keys.entry(&target.job).or_default().push(&target.key);
        }
        let mut jobs = Vec::new();
        for (job, keys) in keys {
            let mut saved = self.saved_job(job).await?;
            let last = saved.form.answers.clone();
            for key in keys {
                answering.reply(&mut saved, key, reply, new_id('a')?)?;
            }
            jobs.push((saved, last));
        }
        self.keep_answers(&mut session, &answering, &jobs, writing)
            .await?;
        Ok(Rows {
            jobs: jobs
                .iter()
                .map(|(saved, _)| self.row_of(&answering, saved))
                .collect(),
            steps: session.steps(),
        })
    }

    /// Stores the answers that changed. Without a change there is no step.
    async fn keep_answers(
        &self,
        session: &mut Session,
        answering: &Answering,
        jobs: &[(SavedJob, Answers)],
        writing: Option<&str>,
    ) -> Result<(), AppError> {
        let writes = jobs
            .iter()
            .filter(|(saved, last)| saved.form.answers != *last)
            .map(|(saved, _)| Write::Form(&saved.id, &saved.form))
            .collect();
        // A person that goes on writing changes the library and not the form, so every form is a part of the step.
        let steps = jobs
            .iter()
            .map(|(saved, last)| JobStep::Answers(saved.id.clone(), last.clone()))
            .collect();
        self.keep_step(session, answering, writes, steps, writing)
            .await
    }

    /// Stores these jobs, and the library when it changed. Without a change there is no step.
    pub(crate) async fn keep_step(
        &self,
        session: &mut Session,
        answering: &Answering,
        mut writes: Vec<Write<'_>>,
        steps: Vec<JobStep>,
        writing: Option<&str>,
    ) -> Result<(), AppError> {
        let is_library_new = answering.library != session.library;
        if writes.is_empty() && !is_library_new {
            return Ok(());
        }
        if is_library_new {
            writes.push(Write::Library(&answering.library));
        }
        self.store.write(&writes).await?;
        let last = std::mem::replace(&mut session.library, Arc::clone(&answering.library));
        let step = Step {
            library: is_library_new.then_some(last),
            ..Step::jobs(steps)
        };
        session.remember(step, writing);
        Ok(())
    }

    /// Says in which country a job is, or lets the posting say it. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the job or the country does not exist, or if it cannot be stored.
    pub async fn choose_country(
        &self,
        id: &str,
        country: Option<String>,
    ) -> Result<SheetView, AppError> {
        if country
            .as_deref()
            .is_some_and(|code| !country::is_code(code))
        {
            return Err(ChangeError::Unfit.into());
        }
        let mut session = self.session.lock().await;
        let mut saved = self.saved_job(id).await?;
        let last = saved.form.answers.clone();
        saved.form.answers.country = country;
        let answering = self.answering(&session);
        let jobs = [(saved, last)];
        self.keep_answers(&mut session, &answering, &jobs, None)
            .await?;
        Ok(self.sheet_view(&session, &jobs[0].0))
    }

    /// Takes the questions of the real form. The answers of the person stay. It is not a step, because the person did
    /// not do it.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, the data is not a form or it cannot be stored.
    pub async fn receive_form(&self, id: &str, data: FormData) -> Result<SheetView, AppError> {
        let (source, questions) = match data {
            FormData::Greenhouse { json } => (Source::Greenhouse, greenhouse::read(&json)?),
            FormData::Page { questions } => (Source::Page, questions),
        };
        let session = self.session.lock().await;
        let mut saved = self.saved_job(id).await?;
        saved.form.replace(source, questions)?;
        self.store
            .write(&[Write::Form(&saved.id, &saved.form)])
            .await?;
        Ok(self.sheet_view(&session, &saved))
    }

    /// The names of the jobs that wait for an answer.
    pub(crate) async fn waiting_jobs(
        &self,
        answering: &Answering,
    ) -> Result<BTreeSet<Id>, AppError> {
        let jobs = self.store.prepared_jobs().await?;
        Ok(jobs
            .into_iter()
            .filter(|job| answering.is_waiting(&Application::from(job)))
            .map(|job| job.id)
            .collect())
    }

    /// The questions that the prepared applications wait for. The same question of several forms is one, when one
    /// answer is right for all of them.
    ///
    /// # Errors
    ///
    /// Fails if the jobs cannot be read.
    pub async fn waiting(&self) -> Result<WaitingView, AppError> {
        let session = self.session.lock().await;
        let answering = self.answering(&session);
        let mut questions: Vec<Waiting> = Vec::new();
        let mut letters = Vec::new();
        let mut places: HashMap<(String, Option<String>), usize> = HashMap::new();
        for job in self.store.prepared_jobs().await? {
            let application = Application::from(&job);
            let letter = answering.letter(&application);
            let mut waits_for_letter = letter == Progress::Unfinished;
            for field in answering.plan(&application, &letter) {
                if !field.is_waiting() {
                    continue;
                }
                if field.requires_letter() {
                    waits_for_letter = true;
                    continue;
                }
                let target = Target {
                    job: job.id.clone(),
                    key: field.asked.key.clone(),
                };
                let name = shared(&field).map(|(_, country)| {
                    let country = country.map(str::to_owned);
                    (same_question(&field.asked.question), country)
                });
                if let Some(name) = name {
                    if let Some(&place) = places.get(&name) {
                        questions[place].targets.push(target);
                        continue;
                    }
                    places.insert(name, questions.len());
                }
                questions.push(Waiting {
                    field,
                    language: job.about.language,
                    targets: vec![target],
                });
            }
            if waits_for_letter {
                letters.push(job.id.clone());
            }
        }
        questions.sort_by_key(|question| std::cmp::Reverse(question.targets.len()));
        Ok(WaitingView {
            questions,
            letters,
            steps: session.steps(),
        })
    }

    fn library_view(&self, session: &Session, language: Language) -> LibraryView {
        let answering = self.answering(session);
        LibraryView {
            offers: answering.offers(language),
            answers: answering
                .library
                .answers
                .iter()
                .rev()
                .map(|saved| SavedAnswer {
                    text: saved.value.text(language),
                    saved: saved.clone(),
                })
                .collect(),
            paragraphs: answering.library.paragraphs.iter().rev().cloned().collect(),
            steps: session.steps(),
        }
    }

    /// The saved answers, with their texts in a language.
    pub async fn library(&self, language: Language) -> LibraryView {
        self.library_view(&*self.session.lock().await, language)
    }

    /// Changes the saved answers. It is one step of undo. `writing` names the field where the person writes, as in
    /// [`App::change`].
    ///
    /// # Errors
    ///
    /// Fails if the answer does not exist, the new one does not fit its question or it cannot be stored. Everything is
    /// then as before.
    pub async fn change_library(
        &self,
        change: LibraryChange,
        language: Language,
        writing: Option<&str>,
    ) -> Result<LibraryView, AppError> {
        let mut session = self.session.lock().await;
        let mut answering = self.answering(&session);
        answering.change(change, language, new_id('a')?)?;
        self.keep_answers(&mut session, &answering, &[], writing)
            .await?;
        Ok(self.library_view(&session, language))
    }
}

#[cfg(test)]
mod tests {
    use lg_core::dossier::Dossier;
    use lg_core::life::{Event, Life, Shown};
    use lg_core::profile::{Person, Profile};
    use lg_forms::answer::{Basis, Period};
    use lg_forms::kind::{Input, Yours};
    use lg_jobs::job::{Field as AboutField, JobChange};

    use super::*;
    use crate::Happened;

    const PUEBLA: &str = "Cocinera\nUbicación: Puebla, México\n\nRequisitos:\n- Cocina\n";
    const MERIDA: &str = "Panadero\nUbicación: Mérida, Yucatán, México\n\nRequisitos:\n- Pan\n";
    const NOWHERE: &str = "Costurera\n\nRequisitos:\n- Máquina recta\n";

    async fn app() -> App {
        let dossier = Dossier {
            profile: Profile {
                person: Person {
                    name: "Lucía Ferrer Montes".to_owned(),
                    email: "lucia@example.com".to_owned(),
                    phone: "222 555 0101".to_owned(),
                    place: "Puebla, Puebla".to_owned(),
                    country: "MX".to_owned(),
                    links: Vec::new(),
                },
                ..Profile::default()
            },
            ..Dossier::default()
        };
        App::sample(&dossier, None).await.expect("an app")
    }

    /// A job whose documents are ready, without the time that they take.
    async fn prepared(app: &App, posting: &str) -> Id {
        let id = app.add_job(posting).await.expect("a job").view.row.id;
        let life = Life::default()
            .next(Event::Prepare)
            .and_then(|life| life.next(Event::Finish(None)))
            .expect("an end");
        app.store
            .write(&[Write::Life(&id, &life)])
            .await
            .expect("a life");
        id
    }

    async fn state(app: &App, id: &Id) -> Shown {
        let jobs = app.jobs().await.expect("the jobs").jobs;
        let row = jobs.into_iter().find(|row| row.id == *id).expect("a row");
        assert_eq!(app.job(id).await.expect("the job").row, row);
        row.state
    }

    async fn waiting(app: &App) -> Vec<Waiting> {
        app.waiting().await.expect("the questions").questions
    }

    fn salary(amount: u64) -> Value {
        Value::Salary {
            cents: amount * 100,
            currency: "MXN".to_owned(),
            period: Period::Month,
            basis: Basis::Net,
        }
    }

    fn write(value: Value) -> Reply {
        Reply::Write { value, here: false }
    }

    fn text(text: &str) -> Value {
        Value::Text {
            text: text.to_owned(),
        }
    }

    fn page(labels: &[&str]) -> FormData {
        FormData::Page {
            questions: labels
                .iter()
                .map(|&label| Question {
                    label: label.to_owned(),
                    ..Question::default()
                })
                .collect(),
        }
    }

    async fn target(app: &App, job: &Id, label: &str) -> Target {
        Target {
            job: job.clone(),
            key: field(app, job, label).await.asked.key,
        }
    }

    async fn field(app: &App, job: &Id, label: &str) -> Field {
        let sheet = app.sheet(job).await.expect("a sheet");
        let mut fields = sheet.fields.into_iter();
        fields
            .find(|field| field.asked.question.label == label)
            .expect("the question")
    }

    fn answer(field: &Field) -> &str {
        match &field.state {
            State::Ready { proposal } | State::Look { proposal } => &proposal.text,
            _ => "",
        }
    }

    #[tokio::test]
    async fn one_answer_is_for_every_job_that_asks_the_same() {
        let app = app().await;
        let jobs = [prepared(&app, PUEBLA).await, prepared(&app, MERIDA).await];
        for job in &jobs {
            assert_eq!(state(&app, job).await, Shown::NeedsYou);
        }
        let questions = waiting(&app).await;
        assert_eq!(questions.len(), 2);
        for (question, value) in questions
            .iter()
            .zip([salary(14_000), Value::Notice { days: 14 }])
        {
            assert_eq!(question.targets.len(), 2);
            app.reply(&question.targets, &write(value), None)
                .await
                .expect("an answer");
        }
        for job in &jobs {
            assert_eq!(state(&app, job).await, Shown::Ready);
        }
        assert!(waiting(&app).await.is_empty());

        // The next job proposes it, and stops for nothing.
        let next = prepared(&app, "Mesera\nUbicación: Oaxaca, México\n").await;
        assert_eq!(state(&app, &next).await, Shown::Ready);
        let asked = field(&app, &next, "Pretensión salarial").await;
        assert!(matches!(asked.state, State::Look { .. }));
        assert_eq!(answer(&asked), "14,000 MXN al mes, neto");

        // A correction in the library reaches all of them, and an undo takes it back.
        let library = app.library(Language::Es).await;
        assert_eq!(library.answers.len(), 2);
        assert!(library.offers.is_empty());
        let id = library.answers[1].saved.id.clone();
        let change = LibraryChange::Write {
            id: id.clone(),
            value: salary(16_000),
        };
        app.change_library(change, Language::Es, None)
            .await
            .expect("a correction");
        for (steps, amount) in [(0, "16,000"), (1, "14,000")] {
            for _ in 0..steps {
                assert!(app.undo().await.expect("an undo").library);
            }
            for job in &jobs {
                let asked = field(&app, job, "Pretensión salarial").await;
                assert_eq!(answer(&asked), format!("{amount} MXN al mes, neto"));
            }
        }

        // Without the answer the applications wait again.
        app.change_library(LibraryChange::Remove { id }, Language::Es, None)
            .await
            .expect("a removal");
        assert_eq!(state(&app, &jobs[0]).await, Shown::NeedsYou);
        assert_eq!(app.library(Language::Es).await.offers.len(), 1);
    }

    #[tokio::test]
    async fn a_salary_without_a_country_stays_in_its_job() {
        let app = app().await;
        let jobs = [
            prepared(&app, NOWHERE).await,
            prepared(&app, "Zapatera\n\nRequisitos:\n- Costura de piel\n").await,
        ];
        let label = "Pretensión salarial";
        let questions = waiting(&app).await;
        let salaries = questions
            .iter()
            .filter(|question| question.field.asked.question.label == label);
        assert_eq!(salaries.count(), 2);
        let salary_of = target(&app, &jobs[0], label).await;
        app.reply(&[salary_of], &write(salary(9_000)), None)
            .await
            .expect("an answer");
        assert!(app.library(Language::Es).await.answers.is_empty());

        let sheet = app
            .choose_country(&jobs[1], Some("MX".to_owned()))
            .await
            .expect("a country");
        assert!(sheet.is_country_chosen);
        let salary_of = target(&app, &jobs[1], label).await;
        app.reply(&[salary_of], &write(salary(9_500)), None)
            .await
            .expect("an answer");
        let answers = app.library(Language::Es).await.answers;
        assert_eq!(answers[0].saved.country.as_deref(), Some("MX"));
        let refused = app.choose_country(&jobs[1], Some("ZZ".to_owned())).await;
        assert!(matches!(refused, Err(AppError::Change(ChangeError::Unfit))));
    }

    #[tokio::test]
    async fn the_place_of_a_job_says_its_country_only_when_it_names_one() {
        let app = app().await;
        let id = prepared(&app, NOWHERE).await;
        for (place, expected) in [
            ("Austin, Texas, United States", Some("US")),
            ("Santiago, Chile", Some("CL")),
            ("Spain or Portugal", None),
            ("Remote", None),
        ] {
            let change = JobChange::Write {
                field: AboutField::Place,
                text: place.to_owned(),
            };
            app.change_job(&id, &[change], None)
                .await
                .expect("a change");
            let sheet = app.sheet(&id).await.expect("a sheet");
            assert_eq!(sheet.country.as_deref(), expected, "{place}");
            assert!(!sheet.is_country_chosen);
        }
    }

    #[tokio::test]
    async fn a_private_question_and_an_answer_that_does_not_fit_are_refused() {
        let app = app().await;
        let id = prepared(&app, PUEBLA).await;
        app.receive_form(&id, page(&["Fecha de nacimiento", "Correo electrónico"]))
            .await
            .expect("a form");
        let birth = target(&app, &id, "Fecha de nacimiento").await;
        let asked = field(&app, &id, "Fecha de nacimiento").await;
        assert_eq!(asked.state, State::Yours { group: Yours::Age });
        for reply in [
            write(text("1990-01-01")),
            Reply::Write {
                value: text("1990-01-01"),
                here: true,
            },
            Reply::Accept,
        ] {
            let refused = app.reply(std::slice::from_ref(&birth), &reply, None).await;
            assert!(matches!(refused, Err(AppError::Answer(AnswerError::Yours))));
        }
        let email = target(&app, &id, "Correo electrónico").await;
        let checked = write(Value::Checked { checked: true });
        let refused = app.reply(&[email, birth], &checked, None).await;
        assert!(matches!(refused, Err(AppError::Answer(AnswerError::Unfit))));
        let stored = app.saved_job(&id).await.expect("the job");
        assert!(stored.form.answers.given.is_empty());
        assert!(app.library(Language::Es).await.answers.is_empty());
    }

    #[tokio::test]
    async fn a_part_of_the_name_is_accepted_once_and_ends_with_the_name() {
        let app = app().await;
        let jobs = [prepared(&app, PUEBLA).await, prepared(&app, MERIDA).await];
        for job in &jobs {
            app.receive_form(job, page(&["Nombre", "Apellidos"]))
                .await
                .expect("a form");
        }
        let asked = field(&app, &jobs[0], "Apellidos").await;
        assert!(matches!(asked.state, State::Look { .. }));
        let last_name = target(&app, &jobs[0], "Apellidos").await;
        app.reply(&[last_name], &Reply::Accept, None)
            .await
            .expect("yes");
        for job in &jobs {
            let asked = field(&app, job, "Apellidos").await;
            assert!(matches!(asked.state, State::Ready { .. }), "{asked:?}");
            assert_eq!(answer(&asked), "Ferrer Montes");
        }
        let name = crate::Change::WriteDetail {
            detail: lg_core::dossier::Detail::Name,
            text: "Lucía Ferrer Soto".to_owned(),
        };
        app.change(&[name], None).await.expect("a name");
        let asked = field(&app, &jobs[0], "Apellidos").await;
        assert!(matches!(asked.state, State::Look { .. }));
        assert_eq!(answer(&asked), "Ferrer Soto");
    }

    #[tokio::test]
    async fn an_undo_never_takes_away_questions_that_arrived_later() {
        let app = app().await;
        let id = prepared(&app, PUEBLA).await;
        let start = target(&app, &id, "¿Cuándo puedes empezar?").await;
        app.reply(&[start], &write(Value::Notice { days: 0 }), None)
            .await
            .expect("an answer");
        app.receive_form(&id, page(&["¿Por qué quieres trabajar aquí?"]))
            .await
            .expect("a form");
        let moved = app.undo().await.expect("an undo");
        assert_eq!((moved.job, moved.library), (None, true));
        assert_eq!(moved.applications, std::slice::from_ref(&id));
        let sheet = app.sheet(&id).await.expect("a sheet");
        assert_eq!((sheet.source, sheet.fields.len()), (Source::Page, 1));
        assert!(app.library(Language::Es).await.answers.is_empty());
        app.redo().await.expect("a redo");
        assert_eq!(app.library(Language::Es).await.answers.len(), 1);
        let sheet = app.sheet(&id).await.expect("a sheet");
        assert_eq!(sheet.source, Source::Page);
    }

    #[tokio::test]
    async fn what_the_person_types_is_one_step() {
        let app = app().await;
        let id = prepared(&app, PUEBLA).await;
        app.receive_form(&id, page(&["Expected salary", "Referral name"]))
            .await
            .expect("a form");
        for label in ["Expected salary", "Referral name"] {
            let target = target(&app, &id, label).await;
            for typed in ["A", "An", "Ana"] {
                app.reply(
                    std::slice::from_ref(&target),
                    &write(text(typed)),
                    Some(label),
                )
                .await
                .expect("an answer");
            }
        }
        for label in ["Referral name", "Expected salary"] {
            assert_eq!(answer(&field(&app, &id, label).await), "Ana");
            app.undo().await.expect("an undo");
            assert_eq!(answer(&field(&app, &id, label).await), "");
        }
    }

    #[tokio::test]
    async fn the_same_answer_again_is_no_step() {
        let app = app().await;
        let id = prepared(&app, PUEBLA).await;
        let start = [target(&app, &id, "¿Cuándo puedes empezar?").await];
        for _ in 0..2 {
            app.reply(&start, &write(Value::Notice { days: 0 }), None)
                .await
                .expect("an answer");
        }
        app.undo().await.expect("an undo");
        assert!(app.library(Language::Es).await.answers.is_empty());
    }

    #[tokio::test]
    async fn an_answer_does_not_make_the_documents_again() {
        let app = app().await;
        let id = prepared(&app, PUEBLA).await;
        let before = app.cv_maker(&id).await.expect("a CV");
        let start = target(&app, &id, "¿Cuándo puedes empezar?").await;
        app.reply(&[start], &write(Value::Notice { days: 0 }), None)
            .await
            .expect("an answer");
        assert!(before == app.cv_maker(&id).await.expect("a CV"));
    }

    #[tokio::test]
    async fn a_copy_of_what_was_sent_keeps_the_answers_of_that_day() {
        let app = app().await;
        let id = prepared(&app, PUEBLA).await;
        let label = "Pretensión salarial";
        let asked = [target(&app, &id, label).await];
        app.reply(&asked, &write(salary(14_000)), None)
            .await
            .expect("an answer");
        app.happen(std::slice::from_ref(&id), Happened::Send { on: None })
            .await
            .expect("it was sent");
        app.reply(&asked, &write(salary(20_000)), None)
            .await
            .expect("another answer");
        let life = app.saved_job(&id).await.expect("the job").life;
        let copy = &life.sending().expect("it was sent").copy;
        let copy = app.store.copy(copy).await.expect("a store");
        let answers = copy.expect("the copy").content.answers;
        let sent: Vec<(&str, &str)> = answers
            .iter()
            .map(|sent| (sent.question.as_str(), sent.answer.as_str()))
            .collect();
        assert_eq!(
            sent,
            [
                ("Nombre completo", "Lucía Ferrer Montes"),
                ("Correo electrónico", "lucia@example.com"),
                ("Teléfono", "222 555 0101"),
                ("Lugar de residencia", "Puebla, Puebla, México"),
                (label, "14,000 MXN al mes, neto"),
            ]
        );
    }

    #[tokio::test]
    async fn a_usual_question_can_be_answered_before_any_form() {
        let app = app().await;
        let offers = app.library(Language::En).await.offers;
        let kinds: Vec<Kind> = offers.iter().map(|offer| offer.kind).collect();
        assert_eq!(kinds, [Kind::ExpectedSalary, Kind::StartDate]);
        assert_eq!(offers[0].country.as_deref(), Some("MX"));
        assert_eq!(offers[0].question.input, Input::Text);
        let change = LibraryChange::Add {
            key: offers[0].key.clone(),
            value: salary(14_000),
        };
        let library = app
            .change_library(change.clone(), Language::En, None)
            .await
            .expect("an answer");
        assert_eq!(library.answers[0].text, "14,000 MXN per month, net");
        assert_eq!(library.offers.len(), 1);
        let again = app.change_library(change, Language::En, None).await;
        assert!(matches!(
            again,
            Err(AppError::Change(ChangeError::Unknown(_)))
        ));
        let id = prepared(&app, PUEBLA).await;
        let asked = field(&app, &id, "Pretensión salarial").await;
        assert_eq!(answer(&asked), "14,000 MXN al mes, neto");
    }
}
