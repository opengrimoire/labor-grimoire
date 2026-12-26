//! What other programs of the person can ask from the open app: a second start to show the window, and the extension to
//! save a job or fill a form. A message of the extension can carry the text of any page, so everything is checked here
//! as if the page had sent it.

use std::error::Error;
use std::io;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use lg_core::profile::Id;
use lg_document::model::Kind;
use lg_forms::answer::{Value, Written};
use lg_forms::form::MOST_QUESTIONS;
use lg_forms::kind::{Asks, Input, Question, Yours, read_form};
use lg_forms::plan::{Field, State};
use lg_host::{
    Answer, Door, Failure, FoundJob, Outcome, Request, Visit, VisitError, Visitor, frame, waiting,
};
use lg_jobs::job::{Field as AboutField, JobChange};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use crate::answers::is_reusable;
use crate::cv::spawn;
use crate::extension::Browser;
use crate::same_job::is_same_job;
use crate::{AddedJob, App, AppError, FileKind, JobRow, Reply, SheetView, Target};

/// Visitors at the same time. The others wait at the door.
const MOST_VISITORS: usize = 8;
/// How long a visitor can take to say what it wants, and to take the answer.
const LONGEST_MESSAGE: Duration = Duration::from_secs(5);
/// How long the door rests after the system could not open it. It rests longer when that happens again.
const SHORTEST_REST: Duration = Duration::from_millis(200);
const LONGEST_REST: Duration = Duration::from_secs(5);
/// Applications that the person can choose from in the page of a form.
const MOST_JOBS: usize = 50;
/// Bytes of a file in one message. In base64 they are a third more, and a message has at most a million.
const PART: usize = 600_000;

/// What the extension asks for.
#[derive(Debug, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
enum Ask {
    /// Whether the app is there.
    Hello {
        /// Which browser it is, when the app has a name for it.
        #[serde(default)]
        browser: Option<Browser>,
    },
    /// Saves the job of a page.
    SaveJob(FoundJob),
    /// The applications that a form can belong to.
    Jobs {
        /// The address of the page.
        address: String,
    },
    /// Which lists of a page the extension has to open to read their options. It keeps nothing.
    Lists {
        /// The questions, in their order.
        questions: Vec<Question>,
    },
    /// Takes the questions of a page, and says what goes in each field.
    Plan {
        /// The application that the person chose.
        job: Id,
        /// The page or the frame with the questions.
        page: String,
        /// The questions, in their order.
        questions: Vec<Question>,
    },
    /// A part of a file of an application.
    File {
        /// The application.
        job: Id,
        /// What the file is.
        document: Kind,
        /// How it is written.
        kind: FileKind,
        /// The revision that came with the first part.
        #[serde(default)]
        revision: Option<String>,
        /// The number of the part. The first one is 0.
        part: usize,
    },
    /// The person says that a proposal is right.
    Accept {
        /// The application.
        job: Id,
        /// The key of the question.
        key: String,
        /// The proposal that the person saw. The app can have another one since then.
        text: String,
    },
    /// The person took back what a fill did, so the form of the application does not need this page either. It can be
    /// the page of another job.
    Forget {
        /// The application.
        job: Id,
        /// The page, as in the plan.
        page: String,
        /// The keys of its questions.
        keys: Vec<String>,
    },
    /// The person wants to use the answer that they wrote in the page in other forms too.
    Keep {
        /// The application.
        job: Id,
        /// The key of the question.
        key: String,
        /// The answer.
        value: Value,
    },
}

/// The app, for the extension.
#[derive(Serialize)]
struct Hello {
    app: &'static str,
}

/// A saved job.
#[derive(Serialize)]
struct Saved {
    job: Choice,
    is_new: bool,
}

/// An application that a form can belong to.
#[derive(Serialize)]
struct Choice {
    id: Id,
    /// The title, or the first words of a job without one.
    title: String,
    company: String,
    /// The page of the form is the one where the person applies to this job.
    is_here: bool,
}

impl Choice {
    fn new(row: JobRow, address: &str) -> Self {
        let about = row.about;
        Self {
            id: row.id,
            title: if about.title.is_empty() {
                row.opening
            } else {
                about.title
            },
            is_here: is_same_job(&about.address, address),
            company: about.company,
        }
    }
}

/// The lists of a page that the extension has to open.
#[derive(Serialize)]
struct Lists {
    /// The positions of their questions.
    open: Vec<usize>,
}

/// What goes in the fields of a page, in the order of its questions.
#[derive(Serialize)]
struct Filling {
    fields: Vec<Place>,
}

/// What goes in one field.
#[derive(Serialize)]
struct Place {
    key: String,
    #[serde(flatten)]
    fill: Fill,
}

/// What happens with a field. The page gets only this, and nothing about where an answer comes from.
#[derive(Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
enum Fill {
    /// It goes in the field.
    Ready { written: Written, text: String },
    /// It goes in the field when the person accepts it.
    Look { written: Written, text: String },
    /// The person has to answer.
    Open {
        /// Other forms can use the answer that the person writes in the page.
        is_reusable: bool,
    },
    /// Only the person answers it.
    Yours { group: Yours },
    /// The app does not know what it asks.
    Unknown,
}

impl From<Field> for Place {
    fn from(field: Field) -> Self {
        let is_reusable = is_reusable(&field);
        let fill = match field.state {
            State::Ready { proposal } => Fill::Ready {
                written: proposal.written,
                text: proposal.text,
            },
            State::Look { proposal } => Fill::Look {
                written: proposal.written,
                text: proposal.text,
            },
            State::Open { .. } => Fill::Open { is_reusable },
            State::Yours { group } => Fill::Yours { group },
            State::Unknown => Fill::Unknown,
        };
        Self {
            key: field.asked.key,
            fill,
        }
    }
}

/// A part of a file.
#[derive(Serialize)]
struct Part {
    name: String,
    /// Another one means that the parts belong to another file.
    revision: String,
    /// How many parts the file has.
    parts: usize,
    /// The bytes in base64.
    data: String,
}

/// Why the app does not do what the extension asks.
enum Refusal {
    App(AppError),
    Why(Failure),
}

impl From<AppError> for Refusal {
    fn from(error: AppError) -> Self {
        Self::App(error)
    }
}

impl Refusal {
    fn why(&self) -> Failure {
        match self {
            Self::Why(why) => *why,
            Self::App(
                AppError::Store(_) | AppError::Folder(..) | AppError::Save(_) | AppError::Random(_),
            ) => Failure::NotKept,
            Self::App(AppError::NoJob(_)) => Failure::NoJob,
            Self::App(_) => Failure::Refused,
        }
    }
}

impl App {
    /// Answers the other programs of the person until nobody waits for this any more. `show` shows the
    /// window, and `report` gets what went wrong. Only the app that has the folder may call it.
    ///
    /// # Errors
    ///
    /// Fails if the system does not give a door. Everything else works without it.
    pub async fn open_door(
        &self,
        data: &Path,
        show: impl Fn() + Clone + Send + Sync + 'static,
        report: impl Fn(&dyn Error) + Clone + Send + Sync + 'static,
    ) -> io::Result<()> {
        let mut door = Door::open(data)?;
        // A job that came before the door was open waits in the folder.
        self.take_waiting(data, &report).await;
        let places = Arc::new(Semaphore::new(MOST_VISITORS));
        // Whoever stops this function stops the visits too.
        let mut visits = JoinSet::new();
        let mut rest = SHORTEST_REST;
        loop {
            while visits.try_join_next().is_some() {}
            let place = Arc::clone(&places)
                .acquire_owned()
                .await
                .map_err(io::Error::other)?;
            let visitor = match door.next().await {
                Ok(visitor) => {
                    rest = SHORTEST_REST;
                    visitor
                }
                // The system can be out of files for a moment. The door has to work after it.
                Err(error) => {
                    report(&error);
                    sleep(rest).await;
                    rest = LONGEST_REST.min(rest * 2);
                    continue;
                }
            };
            let app = self.clone();
            let (show, report) = (show.clone(), report.clone());
            let data = data.to_path_buf();
            visits.spawn(async move {
                if let Err(error) = app.attend(visitor, &data, show, &report).await {
                    report(&error);
                }
                drop(place);
            });
        }
    }

    async fn attend(
        &self,
        visitor: Visitor,
        data: &Path,
        show: impl Fn(),
        report: &(impl Fn(&dyn Error) + Sync),
    ) -> Result<(), VisitError> {
        let (visit, mut stream) = visitor.welcome().await?;
        if visit == Visit::Knock {
            show();
            return Ok(());
        }
        // The program can have left a job at the moment when the door opened.
        self.take_waiting(data, report).await;
        let Some(bytes) = timeout(LONGEST_MESSAGE, frame::read(&mut stream)).await?? else {
            return Ok(());
        };
        let answer = match Request::read(&bytes) {
            Ok(request) => {
                let result = match self.asked(request.ask, report).await {
                    Ok(value) => Outcome::Done { value },
                    Err(trouble) => {
                        if let Refusal::App(error) = &trouble {
                            report(error);
                        }
                        Outcome::Failed { why: trouble.why() }
                    }
                };
                Answer::new(request.id, result)
            }
            Err(answer) => answer,
        };
        let mut bytes = serde_json::to_vec(&answer)?;
        if bytes.len() > frame::LARGEST {
            bytes = serde_json::to_vec(&Answer::failed(answer.id, Failure::TooLarge))?;
        }
        timeout(LONGEST_MESSAGE, frame::write(&mut stream, &bytes)).await??;
        Ok(())
    }

    /// Saves the jobs that wait since the app was closed. A job that cannot be stored now waits longer, and the file of
    /// one that the app refuses stays in the folder.
    async fn take_waiting(&self, data: &Path, report: &(impl Fn(&dyn Error) + Sync)) {
        let folder = data.to_path_buf();
        let jobs = match spawn(move || waiting(&folder).map_err(AppError::Save)).await {
            Ok(jobs) => jobs,
            Err(error) => return report(&error),
        };
        for one in jobs {
            let end = match &one.job {
                Ok(job) => match self.save_found(job).await {
                    Ok(_) => one.done(),
                    Err(error) => {
                        report(&error);
                        if matches!(Refusal::App(error).why(), Failure::NotKept) {
                            return;
                        }
                        one.set_aside()
                    }
                },
                Err(error) => {
                    report(error);
                    one.set_aside()
                }
            };
            match end {
                // Another visit was faster. The same job twice is one job.
                Err(error) if error.kind() != io::ErrorKind::NotFound => report(&error),
                _ => {}
            }
        }
    }

    async fn asked(
        &self,
        ask: Json,
        report: &(impl Fn(&dyn Error) + Sync),
    ) -> Result<Json, Refusal> {
        let ask = serde_json::from_value(ask).map_err(|_| Refusal::Why(Failure::Unreadable))?;
        let value = match ask {
            Ask::Hello { browser } => {
                // The day of the last visit is not worth a refusal.
                if let Some(browser) = browser
                    && let Err(error) = self.see_extension(browser).await
                {
                    report(&error);
                }
                serde_json::to_value(Hello {
                    app: env!("CARGO_PKG_VERSION"),
                })
            }
            Ask::SaveJob(job) => {
                let added = self.save_found(&job).await?;
                serde_json::to_value(Saved {
                    is_new: added.is_new,
                    job: Choice::new(added.view.row, &job.address),
                })
            }
            Ask::Jobs { address } => serde_json::to_value(self.choices(&address).await?),
            Ask::Lists { questions } => {
                if questions.len() > MOST_QUESTIONS {
                    return Err(Refusal::Why(Failure::Refused));
                }
                serde_json::to_value(lists_to_open(&questions))
            }
            Ask::Plan {
                job,
                page,
                questions,
            } => {
                let (sheet, places) = self.read_page(&job, &page, questions).await?;
                self.tell(Some(&job), true);
                serde_json::to_value(filling(sheet, places))
            }
            Ask::File {
                job,
                document,
                kind,
                revision,
                part,
            } => {
                let file = self
                    .file(&job, document, kind, |error| report(error))
                    .await?;
                let (name, bytes) = file.ok_or(Refusal::Why(Failure::NotReady))?;
                serde_json::to_value(part_of(name, &bytes, revision.as_deref(), part)?)
            }
            Ask::Accept { job, key, text } => {
                let sheet = self.sheet(&job).await?;
                let field = sheet.fields.iter().find(|field| field.asked.key == key);
                let is_there = field.is_some_and(|field| match &field.state {
                    State::Ready { proposal } | State::Look { proposal } => proposal.text == text,
                    _ => false,
                });
                if !is_there {
                    return Err(Refusal::Why(Failure::Changed));
                }
                self.reply_there(&job, key, &Reply::Accept).await?;
                serde_json::to_value(())
            }
            Ask::Forget { job, page, keys } => {
                self.forget_page(&job, &page, &keys).await?;
                self.tell(Some(&job), true);
                serde_json::to_value(())
            }
            Ask::Keep { job, key, value } => {
                let is_plain = matches!(
                    value,
                    Value::Text { .. } | Value::Options { .. } | Value::Checked { .. }
                );
                let sheet = self.sheet(&job).await?;
                let field = sheet.fields.iter().find(|field| field.asked.key == key);
                let is_open = field.is_some_and(|field| {
                    matches!(field.state, State::Open { .. }) && is_reusable(field)
                });
                if !is_plain || !is_open {
                    return Err(Refusal::Why(Failure::Refused));
                }
                let reply = Reply::Write { value, here: false };
                self.reply_there(&job, key, &reply).await?;
                serde_json::to_value(())
            }
        };
        value.map_err(|_| Refusal::Why(Failure::Unreadable))
    }

    /// Saves the job of a page. The page often says the title and the company better than its text, but its words are
    /// not better than those of anybody else: one that cannot be a field is left out.
    async fn save_found(&self, found: &FoundJob) -> Result<AddedJob, AppError> {
        let texts = [
            (AboutField::Title, &found.title),
            (AboutField::Company, &found.company),
            (AboutField::Place, &found.place),
            (AboutField::Salary, &found.salary),
            (AboutField::Contract, &found.contract),
        ];
        let mut changes: Vec<JobChange> = texts
            .into_iter()
            .filter(|(_, text)| !text.trim().is_empty())
            .map(|(field, text)| JobChange::Write {
                field,
                text: text.clone(),
            })
            .collect();
        changes.push(JobChange::WriteAddress {
            text: found.address.clone(),
        });
        if let Ok(date) = found.posted.parse() {
            changes.push(JobChange::WritePosted { date: Some(date) });
        }
        let added = self.add_with(&found.text, changes).await?;
        if added.is_new {
            self.tell(Some(&added.view.row.id), true);
        }
        Ok(added)
    }

    /// Answers a question for the person, who said it in the page.
    async fn reply_there(&self, job: &Id, key: String, reply: &Reply) -> Result<(), AppError> {
        let target = Target {
            job: job.clone(),
            key,
        };
        self.reply(&[target], reply, None).await?;
        self.tell(Some(job), true);
        Ok(())
    }

    /// The applications that did not go out yet. Those of this page are first, and then the newest ones.
    async fn choices(&self, address: &str) -> Result<Vec<Choice>, AppError> {
        let jobs = self.jobs().await?.jobs;
        let mut choices: Vec<Choice> = jobs
            .into_iter()
            .filter(|row| row.sent.is_none() && row.closed.is_none())
            .map(|row| Choice::new(row, address))
            .collect();
        choices.sort_by_key(|choice| !choice.is_here);
        choices.truncate(MOST_JOBS);
        Ok(choices)
    }
}

/// Finds the lists without options that belong to a question that the app knows. A page can notice that a list opens, so
/// the others stay closed.
fn lists_to_open(questions: &[Question]) -> Lists {
    let open = questions
        .iter()
        .zip(read_form(questions))
        .enumerate()
        .filter(|(_, (question, asks))| {
            matches!(question.input, Input::Choice | Input::Choices)
                && question.options.is_empty()
                && matches!(asks, Asks::Known(_) | Asks::FollowUp)
        })
        .map(|(position, _)| position)
        .collect();
    Lists { open }
}

fn filling(sheet: SheetView, places: Range<usize>) -> Filling {
    let fields = sheet.fields.into_iter();
    Filling {
        fields: fields
            .skip(places.start)
            .take(places.len())
            .map(Place::from)
            .collect(),
    }
}

fn part_of(name: String, bytes: &[u8], asked: Option<&str>, part: usize) -> Result<Part, Refusal> {
    let revision = BASE64_STANDARD.encode(Sha256::digest(bytes));
    if asked.is_some_and(|asked| asked != revision) {
        return Err(Refusal::Why(Failure::Changed));
    }
    let mut parts = bytes.chunks(PART);
    Ok(Part {
        name,
        revision,
        parts: parts.len(),
        data: BASE64_STANDARD.encode(parts.nth(part).ok_or(Refusal::Why(Failure::Refused))?),
    })
}

#[cfg(test)]
mod tests {
    use lg_core::dossier::Dossier;
    use lg_core::life::Outcome as End;
    use lg_core::profile::{Person, Profile};
    use lg_host::{EXTENSION, knock, leave, visit};
    use serde_json::json;
    use tempfile::TempDir;
    use tokio::sync::mpsc;
    use tokio::task::AbortHandle;

    use super::*;
    use crate::extension::tests::{FILES, Home};
    use crate::{BrowserState, Happened};

    const POSTING: &str = "Cocinera\nUbicación: Puebla, México\n\nRequisitos:\n- Cocina\n";
    const PAGE: &str = "https://jobs.example.com/casa-nube/42";

    /// An open app with its door.
    struct Open {
        app: App,
        data: TempDir,
        door: AbortHandle,
        shown: mpsc::UnboundedReceiver<()>,
    }

    impl Drop for Open {
        fn drop(&mut self) {
            self.door.abort();
        }
    }

    impl Open {
        async fn new(waiting: &[FoundJob]) -> Self {
            let profile = Profile {
                person: Person {
                    name: "Lucía Ferrer Montes".to_owned(),
                    email: "lucia@example.com".to_owned(),
                    ..Person::default()
                },
                ..Profile::default()
            };
            let dossier = Dossier {
                profile,
                ..Dossier::default()
            };
            Self::of(App::sample(&dossier, None).await.expect("an app"), waiting).await
        }

        async fn of(app: App, waiting: &[FoundJob]) -> Self {
            let data = tempfile::tempdir().expect("a folder");
            for job in waiting {
                leave(data.path(), job).expect("a job that waits");
            }
            let (show, shown) = mpsc::unbounded_channel();
            let door = tokio::spawn({
                let (app, data) = (app.clone(), data.path().to_path_buf());
                async move {
                    let show = move || show.send(()).expect("the test is there");
                    let end = app.open_door(&data, show, |error| eprintln!("{error}"));
                    end.await.expect("a door");
                }
            });
            let open = Self {
                app,
                data,
                door: door.abort_handle(),
                shown,
            };
            knock(open.data.path()).await.expect("an open door");
            open
        }

        async fn ask(&self, ask: Json) -> Outcome {
            let mut stream = visit(self.data.path(), Visit::Browser)
                .await
                .expect("a visit");
            let request = json!({ "version": lg_host::VERSION, "id": 7, "ask": ask });
            let bytes = serde_json::to_vec(&request).expect("a request");
            frame::write(&mut stream, &bytes).await.expect("a question");
            let bytes = frame::read(&mut stream).await.expect("a frame");
            let answer: Answer =
                serde_json::from_slice(&bytes.expect("an answer")).expect("an answer");
            assert_eq!(answer.id, 7);
            answer.result
        }

        async fn done(&self, ask: Json) -> Json {
            match self.ask(ask).await {
                Outcome::Done { value } => value,
                other => panic!("{other:?}"),
            }
        }

        async fn failed(&self, ask: Json) -> Failure {
            match self.ask(ask).await {
                Outcome::Failed { why } => why,
                other => panic!("{other:?}"),
            }
        }

        /// Saves the job of [`POSTING`] and gives its name.
        async fn save(&self) -> Json {
            let saved = json!({ "ask": "save_job", "address": PAGE, "text": POSTING });
            self.done(saved).await["job"]["id"].clone()
        }
    }

    #[tokio::test]
    async fn a_second_start_shows_the_window_of_the_first() {
        let mut open = Open::new(&[]).await;
        knock(open.data.path()).await.expect("a second start");
        for _ in 0..2 {
            timeout(LONGEST_MESSAGE, open.shown.recv())
                .await
                .expect("in time")
                .expect("the window");
        }
    }

    #[tokio::test]
    async fn the_extension_learns_which_app_is_there_and_nothing_else_is_guessed() {
        let open = Open::new(&[]).await;
        let app = open.done(json!({ "ask": "hello" })).await;
        assert_eq!(app, json!({ "app": env!("CARGO_PKG_VERSION") }));
        for ask in [
            json!("hello"),
            json!({ "ask": "profile" }),
            json!({ "ask": "jobs" }),
            json!({ "ask": "jobs", "address": PAGE, "all": true }),
        ] {
            assert_eq!(open.failed(ask).await, Failure::Unreadable);
        }
        let ask = json!({ "ask": "plan", "job": "j-gone", "page": "", "questions": [] });
        assert_eq!(open.failed(ask).await, Failure::NoJob);
        assert!(EXTENSION.origin().starts_with("chrome-extension://"));
    }

    #[test]
    fn the_app_understands_everything_that_the_extension_asks() {
        let file = include_str!("../../../fixtures/boundary/extensions.json");
        let file: serde_json::Value = serde_json::from_str(file).expect("a file");
        let asks = file["asks"].as_array().expect("a list");
        assert!(!asks.is_empty());
        for ask in asks {
            assert!(serde_json::from_value::<Ask>(ask.clone()).is_ok(), "{ask}");
        }
    }

    #[test]
    fn the_extension_understands_a_saved_job() {
        let file = include_str!("../../../fixtures/boundary/extensions.json");
        let file: serde_json::Value = serde_json::from_str(file).expect("a file");
        let saved = Saved {
            job: Choice {
                id: serde_json::from_value(file["saved"]["job"]["id"].clone()).expect("an id"),
                title: "Head baker".into(),
                company: "Roble Bakery".into(),
                is_here: false,
            },
            is_new: true,
        };
        assert_eq!(serde_json::to_value(saved).expect("a value"), file["saved"]);
    }

    #[test]
    fn the_extension_understands_what_goes_in_a_form() {
        let file = include_str!("../../../fixtures/boundary/extensions.json");
        let file: serde_json::Value = serde_json::from_str(file).expect("a file");
        let written = |text: &str, written| (text.to_owned(), written);
        let ready = |(text, written)| Fill::Ready { written, text };
        let look = |(text, written)| Fill::Look { written, text };
        let fills = [
            ready(written("Ana", Written::Text { text: "Ana".into() })),
            look(written("No", Written::Options { options: vec![1] })),
            look(written("", Written::Checked { checked: true })),
            ready(written("", Written::Cv)),
            ready(written("", Written::Letter)),
            Fill::Open { is_reusable: true },
            Fill::Yours {
                group: Yours::MaritalStatus,
            },
            Fill::Unknown,
        ];
        let fields = fills.into_iter().zip(1..).map(|(fill, number)| Place {
            key: format!("k{number}"),
            fill,
        });
        let filling = Filling {
            fields: fields.collect(),
        };
        let lists = Lists { open: vec![0, 3] };
        let part = Part {
            name: "Ana Roble CV.pdf".into(),
            revision: "abc".into(),
            parts: 2,
            data: "JVBERg==".into(),
        };
        let value = |value: Result<serde_json::Value, _>| value.expect("a value");
        assert_eq!(value(serde_json::to_value(filling)), file["filling"]);
        assert_eq!(value(serde_json::to_value(lists)), file["lists"]);
        assert_eq!(value(serde_json::to_value(part)), file["part"]);
    }

    #[tokio::test]
    async fn a_browser_that_speaks_is_shown_as_connected() {
        let home = Home::new(&[Browser::Chromium]);
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        let app = app.connecting_with(home.connector(FILES));
        app.connect_browsers().await.expect("a connection");
        let open = Open::of(app, &[]).await;

        let hello = json!({ "ask": "hello", "browser": "netscape" });
        assert_eq!(open.failed(hello).await, Failure::Unreadable);
        open.done(json!({ "ask": "hello", "browser": "chromium" }))
            .await;
        let progress = timeout(LONGEST_MESSAGE, open.app.progress(0)).await;
        let progress = progress.expect("in time").expect("the news");
        assert!(progress.from_browser);
        let view = open.app.extension().await.expect("a view").expect("a view");
        assert!(matches!(view.browsers[0].state, BrowserState::Seen { .. }));
    }

    #[tokio::test]
    async fn only_the_lists_of_questions_that_the_app_knows_may_be_opened() {
        let open = Open::new(&[]).await;
        let list = |label: &str| json!({ "label": label, "input": "choice" });
        let questions = json!([
            list("Country"),
            list("Gender"),
            list("Favorite spoon"),
            { "label": "Email" },
            { "label": "Do you need sponsorship?", "input": "choice", "options": ["Yes", "No"] },
            list("How did you hear about this job?"),
        ]);
        let ask = json!({ "ask": "lists", "questions": questions });
        assert_eq!(open.done(ask).await, json!({ "open": [0, 5] }));
        assert!(open.app.jobs().await.expect("the jobs").jobs.is_empty());

        let many = vec![list("Country"); MOST_QUESTIONS + 1];
        let ask = json!({ "ask": "lists", "questions": many });
        assert_eq!(open.failed(ask).await, Failure::Refused);
    }

    #[tokio::test]
    async fn a_job_of_a_page_has_the_fields_of_the_page() {
        let open = Open::new(&[]).await;
        let ask = json!({
            "ask": "save_job", "address": PAGE, "text": POSTING, "title": "Cocinera de línea",
            "company": "Casa Nube", "posted": "yesterday",
        });
        let saved = open.done(ask.clone()).await;
        assert_eq!(saved["is_new"], true);
        assert_eq!(saved["job"]["title"], "Cocinera de línea");
        let progress = open.app.progress(0).await.expect("the news");
        assert!(progress.from_browser);
        let about = &progress.jobs[0].about;
        assert_eq!(about.company, "Casa Nube");
        // The page said no place, so the one of the text stays. A day that is no day is left out.
        assert_eq!(about.place, "Puebla, México");
        assert_eq!(about.posted, None);

        assert_eq!(open.done(ask).await["is_new"], false);
        let short = json!({ "ask": "save_job", "address": PAGE, "text": "" });
        assert_eq!(open.failed(short).await, Failure::Refused);
        assert_eq!(open.app.jobs().await.expect("the jobs").jobs.len(), 1);
    }

    #[tokio::test]
    async fn one_text_can_be_the_posting_of_two_jobs() {
        let open = Open::new(&[]).await;
        let job = |page: &str, place: &str| {
            json!({
                "ask": "save_job", "address": format!("https://casanube.example/{page}"), "text": POSTING,
                "title": "Cocinera", "company": "Casa Nube", "place": place,
            })
        };
        let puebla = open.done(job("jobs/1", "Puebla")).await;
        let toluca = open.done(job("jobs/2", "Toluca")).await;
        assert_eq!(toluca["is_new"], true);
        // Each page finds its own job again, also from another link and after a correction.
        let change = [JobChange::Write {
            field: AboutField::Place,
            text: "Metepec".to_owned(),
        }];
        let id = toluca["job"]["id"].as_str().expect("a job");
        open.app
            .change_job(id, &change, None)
            .await
            .expect("a change");
        for (page, place, saved) in [
            ("jobs/2", "Toluca", &toluca),
            ("other/1", "Puebla", &puebla),
        ] {
            let again = open.done(job(page, place)).await;
            assert_eq!(again["is_new"], false);
            assert_eq!(again["job"]["id"], saved["job"]["id"]);
        }
        assert_eq!(open.app.jobs().await.expect("the jobs").jobs.len(), 2);
    }

    #[tokio::test]
    async fn jobs_that_waited_are_there_when_the_app_opens() {
        let job = |text: &str| FoundJob {
            address: PAGE.to_owned(),
            text: text.to_owned(),
            ..FoundJob::default()
        };
        let other = POSTING.replace("Cocinera", "Panadera");
        // Twice the same job is one, and a text that is no posting does not stop the others.
        let open = Open::new(&[job(POSTING), job(""), job(POSTING), job(&other)]).await;
        assert_eq!(open.app.jobs().await.expect("the jobs").jobs.len(), 2);
        assert!(waiting(open.data.path()).expect("the folder").is_empty());
        let folder = lg_host::browser_folder(open.data.path()).join("waiting");
        let kept = std::fs::read_dir(folder).expect("the folder").count();
        assert_eq!(kept, 1, "the person can still find what was not saved");
    }

    #[tokio::test]
    async fn the_application_of_the_page_is_the_first_choice() {
        let open = Open::new(&[]).await;
        let first = open.save().await;
        let other = POSTING.replace("Cocinera", "Panadera");
        open.app.add_job(&other).await.expect("a newer job");
        let address = format!("{PAGE}/apply?source=board");
        let ask = json!({ "ask": "jobs", "address": address });
        let choices = open.done(ask).await;
        assert_eq!(choices.as_array().map(Vec::len), Some(2));
        assert_eq!(choices[0]["id"], first);
        assert_eq!(choices[0]["is_here"], true);
        assert_eq!(choices[1]["is_here"], false);
    }

    #[tokio::test]
    async fn a_page_with_another_text_is_the_same_job_until_it_is_closed() {
        let open = Open::new(&[]).await;
        let save = |place: &str, text: &str| json!({ "ask": "save_job", "address": PAGE, "title": "Cocinera", "place": place, "text": text });
        let first = open.done(save("Puebla", POSTING)).await;
        let other = format!("{POSTING}\n12 personas se postularon");
        let again = open.done(save("Puebla", &other)).await;
        assert_eq!(again["is_new"], false);
        assert_eq!(again["job"]["id"], first["job"]["id"]);
        let elsewhere = open.done(save("Toluca", &other)).await;
        assert_eq!(elsewhere["is_new"], true);

        let id: Id = first["job"]["id"].as_str().expect("a name").to_owned();
        let on = open.app.now().date();
        let close = Happened::Close {
            outcome: End::NoAnswer,
            on: Some(on),
        };
        let ids = std::slice::from_ref(&id);
        open.app.happen(ids, close).await.expect("an end");
        let later = open
            .done(save("Puebla", "Cocinera\nPuebla\nVuelve la vacante"))
            .await;
        assert_eq!(later["is_new"], true);
    }

    #[tokio::test]
    async fn an_accepted_proposal_is_the_one_that_the_person_saw() {
        let open = Open::new(&[]).await;
        let job = open.save().await;
        let questions = json!([{ "label": "Nombre", "input": "text" }]);
        let plan = json!({ "ask": "plan", "job": job, "page": "1", "questions": questions });
        let field = open.done(plan.clone()).await["fields"][0].clone();
        assert_eq!(field["is"], "look");
        let accept =
            |text: &str| json!({ "ask": "accept", "job": job, "key": field["key"], "text": text });
        assert_eq!(open.failed(accept("Ana")).await, Failure::Changed);
        assert_eq!(open.done(plan.clone()).await["fields"][0]["is"], "look");
        let seen = field["text"].as_str().expect("a text");
        // The page can lose the first answer of the app, so the second one is good too.
        for _ in 0..2 {
            open.done(accept(seen)).await;
            assert_eq!(open.done(plan.clone()).await["fields"][0]["is"], "ready");
        }
    }

    #[tokio::test]
    async fn an_undone_page_leaves_the_form_of_the_application() {
        let open = Open::new(&[]).await;
        let job = open.save().await;
        let id = job.as_str().expect("a name");
        let labels = || async {
            let sheet = open.app.sheet(id).await.expect("the form");
            let labels = sheet.fields.into_iter();
            labels
                .map(|field| field.asked.question.label)
                .collect::<Vec<_>>()
        };
        let usual = labels().await;
        let questions = json!([{ "label": "Favorite spoon", "input": "text" }]);
        let plan = json!({ "ask": "plan", "job": job, "page": "1", "questions": questions });
        let filling = open.done(plan).await;
        assert_eq!(labels().await, ["Favorite spoon"]);
        let keys = [&filling["fields"][0]["key"]];
        open.done(json!({ "ask": "forget", "job": job, "page": "1", "keys": keys }))
            .await;
        assert_eq!(labels().await, usual);
    }

    #[tokio::test]
    async fn a_page_gets_what_goes_in_its_fields_and_no_more() {
        let open = Open::new(&[]).await;
        let job = open.save().await;
        let plan = |page: &str, labels: &[&str]| {
            let questions: Vec<Json> = labels
                .iter()
                .map(|label| json!({ "label": label, "input": "text" }))
                .collect();
            json!({ "ask": "plan", "job": job, "page": page, "questions": questions })
        };
        let first = open.done(plan("1", &["Email", "Gender"])).await;
        let first = first["fields"].as_array().expect("the fields");
        assert_eq!(first.len(), 2);
        assert_eq!(first[0]["is"], "ready");
        assert_eq!(first[0]["text"], "lucia@example.com");
        assert_eq!(first[1]["is"], "yours");
        assert!(first[1].get("text").is_none());

        let second = open.done(plan("2", &["Favorite spoon"])).await;
        let second = second["fields"].as_array().expect("the fields");
        assert_eq!(second.len(), 1);
        assert_ne!(second[0]["is"], "ready");
        let sheet = open.app.sheet(job.as_str().expect("a name")).await;
        assert_eq!(sheet.expect("the form").fields.len(), 3);
    }

    #[tokio::test]
    async fn an_answer_from_a_page_goes_in_other_forms_when_it_says_everything() {
        let open = Open::new(&[]).await;
        let first = open.save().await;
        let other = POSTING.replace("Cocinera", "Panadera");
        let other = open
            .app
            .add_job(&other)
            .await
            .expect("another job")
            .view
            .row;
        let labels = [
            "Are you willing to travel?",
            "Expected salary",
            "Gender",
            "Email",
            "Favorite spoon",
        ];
        let questions: Vec<Json> = labels
            .iter()
            .map(|label| json!({ "label": label, "input": "text" }))
            .collect();
        let plan =
            |job: &Json| json!({ "ask": "plan", "job": job, "page": "1", "questions": questions });
        let value = json!({ "is": "text", "text": "Two days a month" });
        let keep = |key: &Json, value: &Json| json!({ "ask": "keep", "job": first, "key": key, "value": value });

        let fields = open.done(plan(&first)).await["fields"].clone();
        let is: Vec<&Json> = (0..labels.len()).map(|at| &fields[at]["is"]).collect();
        assert_eq!(is, ["open", "open", "yours", "ready", "unknown"]);
        assert_eq!(fields[0]["is_reusable"], true);
        assert_eq!(fields[1]["is_reusable"], false, "a number is not a salary");
        for at in 1..labels.len() {
            let refused = open.failed(keep(&fields[at]["key"], &value)).await;
            assert_eq!(refused, Failure::Refused, "{}", labels[at]);
        }
        let salary = json!({ "is": "notice", "days": 3 });
        let refused = open.failed(keep(&fields[0]["key"], &salary)).await;
        assert_eq!(
            refused,
            Failure::Refused,
            "a page gives only what a field has"
        );

        open.done(keep(&fields[0]["key"], &value)).await;
        // In another application the person looks at it first.
        for (job, is) in [(first.clone(), "ready"), (json!(other.id), "look")] {
            let again = open.done(plan(&job)).await;
            assert_eq!(again["fields"][0]["is"], is);
            assert_eq!(again["fields"][0]["text"], "Two days a month");
        }
    }

    #[tokio::test]
    async fn a_file_comes_in_parts_of_the_same_file() {
        let open = Open::new(&[]).await;
        let job = open.save().await;
        let id: Id = job.as_str().expect("a name").to_owned();
        let file = |more: Json| {
            let mut ask =
                json!({ "ask": "file", "job": job, "document": "cv", "kind": "pdf", "part": 0 });
            for (name, value) in more.as_object().expect("fields") {
                ask[name] = value.clone();
            }
            ask
        };
        assert_eq!(open.failed(file(json!({}))).await, Failure::NotReady);

        let ids = std::slice::from_ref(&id);
        let start = open.app.happen(ids, Happened::Prepare).await;
        start.expect("a start");
        let app = open.app.clone();
        let work = tokio::spawn(async move { app.work(|error| panic!("{error}")).await });
        // The first one is the saved job.
        open.app.progress(1).await.expect("the documents");
        work.abort();
        let part = open.done(file(json!({}))).await;
        assert_eq!(part["parts"], 1);
        let data = BASE64_STANDARD.decode(part["data"].as_str().expect("the bytes"));
        assert!(data.expect("base64").starts_with(b"%PDF"));
        let same = json!({ "revision": part["revision"] });
        assert_eq!(open.done(file(same)).await, part);
        let old = json!({ "revision": "old" });
        assert_eq!(open.failed(file(old)).await, Failure::Changed);
        assert_eq!(
            open.failed(file(json!({ "part": 1 }))).await,
            Failure::Refused
        );
        assert_eq!(
            open.failed(file(json!({ "document": "letter" }))).await,
            Failure::NotReady
        );
    }

    #[test]
    fn a_long_file_has_several_parts_that_fit_in_a_message() {
        let bytes = vec![7; PART * 2 + 1];
        let mut whole = Vec::new();
        for number in 0..3 {
            let Ok(part) = part_of("CV.pdf".to_owned(), &bytes, None, number) else {
                panic!("part {number}");
            };
            assert_eq!(part.parts, 3);
            assert!(serde_json::to_vec(&part).expect("a message").len() < frame::LARGEST);
            whole.extend(BASE64_STANDARD.decode(part.data).expect("base64"));
        }
        assert_eq!(whole, bytes);
    }

    #[tokio::test]
    async fn a_silent_visitor_does_not_stop_the_others() {
        let open = Open::new(&[]).await;
        let _silent = visit(open.data.path(), Visit::Browser).await.expect("one");
        let mut noisy = visit(open.data.path(), Visit::Browser).await.expect("two");
        frame::write(&mut noisy, b"no json").await.expect("a noise");
        open.done(json!({ "ask": "hello" })).await;
        let bytes = frame::read(&mut noisy).await.expect("a frame");
        let answer: Answer = serde_json::from_slice(&bytes.expect("words")).expect("an answer");
        assert_eq!(answer, Answer::failed(0, Failure::Unreadable));
    }
}
