//! The times and the memory that the app promises, on a release build: `pnpm run measure`. A debug build measures
//! nothing, because it is many times slower. The import of a CV has its limit in `people.rs`, also in a debug build.
//!
//! The limits are for a computer with 8 slow cores that has other work. A good result is far below them.

mod common;

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use common::people;
use lg_app::{App, Dossier, Happened, JobChange, Setting};
use lg_core::life::{Event, Life};
use lg_document::image;
use lg_forms::form::{Form, Source};
use lg_forms::kind::{Input, Question};
use lg_jobs::job::Field;
use lg_jobs::plan::Decision;
use lg_store::{SavedJob, Store, Write};

const PERSON: &str = "ben-carter";
const POSTING: &str = include_str!("../../../fixtures/jobs/ben-carter-1.txt");
const QUESTIONS: &str = include_str!("../../../fixtures/questions/spanish.json");

/// How many applications one press of a button prepares.
const APPLICATIONS: usize = 20;
/// How long the person does nothing between two looks at the app.
const REST: Duration = Duration::from_millis(50);
/// How many times a line of the CV changes.
const CHANGES: usize = 200;

/// How many jobs the person has saved, how many of them have an open application, and how many questions each form has.
const SAVED: usize = 5_000;
const OPEN: usize = 100;
const ASKED: usize = 20;
/// How many jobs one transaction writes.
const TOGETHER: usize = 500;
/// How many times each page of the list is read.
const READS: usize = 10;

/// The part of a labeled question that a form has.
#[derive(serde::Deserialize)]
struct Labeled {
    label: String,
    options: Vec<String>,
}

/// Prints each result with its limit, and counts the ones that are over it.
#[derive(Default)]
struct Budgets {
    over: usize,
}

impl Budgets {
    fn check(&mut self, what: &str, found: u128, limit: u128, unit: &str) {
        let is_over = found > limit;
        self.over += usize::from(is_over);
        let result = if is_over { "OVER" } else { "pass" };
        println!("{result}  {what}: {found} {unit} (limit {limit})");
    }

    fn time(&mut self, what: &str, found: Duration, limit: u128) {
        self.check(what, found.as_millis(), limit, "ms");
    }

    /// The first time and the middle of all. The first one also fills what the app remembers.
    fn times(&mut self, what: &str, mut all: Vec<Duration>, first: u128, middle: u128) {
        self.time(&format!("{what}, first"), all[0], first);
        all.sort();
        self.time(&format!("{what}, middle"), all[all.len() / 2], middle);
    }

    /// The most memory that this program had, where the system tells it as Linux does.
    fn memory(&mut self, what: &str, limit: u128) {
        let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
        let line = status.lines().find(|line| line.starts_with("VmHWM:"));
        let kilobytes = line.and_then(|line| line.split_whitespace().nth(1)?.parse::<u128>().ok());
        match kilobytes {
            Some(kilobytes) => self.check(what, kilobytes / 1024, limit, "MB"),
            None => println!("skip  {what}: this system does not tell it"),
        }
    }
}

fn dossier() -> Dossier {
    let profile = people().into_iter().find(|person| person.id == PERSON);
    Dossier {
        profile: profile.expect("the person"),
        ..Dossier::default()
    }
}

/// A posting that is not the same as the others.
fn posting(number: usize) -> String {
    format!("Position {number}\n{POSTING}")
}

/// Opens the database of a closed app.
async fn store(home: &Path) -> Store {
    let mut files = fs::read_dir(home).expect("a home").filter_map(Result::ok);
    let database = files
        .find(|file| file.path().extension().is_some_and(|end| end == "sqlite"))
        .expect("a database");
    Store::open(&database.path()).await.expect("the database")
}

/// Makes a home with the invented person, whose facts are all confirmed.
async fn home() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a folder");
    drop(App::open(folder.path()).await.expect("an app"));
    let store = store(folder.path()).await;
    let dossier = dossier();
    store
        .write(&[Write::Dossier(&dossier)])
        .await
        .expect("a person");
    store.close().await;
    folder
}

async fn add(app: &App, text: &str) -> String {
    app.add_job(text).await.expect("a job").view.row.id
}

/// Takes out one line of the CV or brings it back, and draws the page as the interface does.
async fn change_and_draw(app: &App, id: &str, lines: &[String], turn: usize) -> Duration {
    let decide = JobChange::Decide {
        id: lines[turn / 2 % lines.len()].clone(),
        decision: if turn.is_multiple_of(2) {
            Decision::LeaveOut
        } else {
            Decision::Automatic
        },
    };
    let start = Instant::now();
    app.change_job(id, &[decide], None).await.expect("a change");
    let cv = app.cv(id).await.expect("a CV");
    image::draw(&cv.document).expect("a page");
    start.elapsed()
}

async fn lines(app: &App, id: &str) -> Vec<String> {
    let cv = app.cv(id).await.expect("a CV");
    cv.choices.into_iter().map(|choice| choice.id).collect()
}

/// Waits until this number of applications ended, and says when the first one and the last one did.
async fn wait(app: &App, count: usize, start: Instant) -> (Duration, Duration) {
    let before = app.progress(0).await.expect("the progress").number;
    let (mut number, mut first) = (before, None);
    while number < count {
        number = app.progress(number).await.expect("the progress").number;
        first.get_or_insert(start.elapsed());
    }
    (first.unwrap_or_default(), start.elapsed())
}

/// Prepares many applications while the person uses another one.
async fn prepare(budgets: &mut Budgets) {
    let home = home().await;
    let app = App::open(home.path()).await.expect("an app");
    let mut ids = Vec::new();
    // The last one stays on the screen, and nobody prepares it.
    for number in 0..=APPLICATIONS {
        ids.push(add(&app, &posting(number)).await);
    }
    let on_screen = ids.pop().expect("a job");
    let lines = lines(&app, &on_screen).await;
    let worker = app.clone();
    tokio::spawn(async move { worker.work(|error| eprintln!("{error}")).await });

    let start = Instant::now();
    app.happen(&ids, Happened::Prepare).await.expect("a start");
    budgets.time("the button that prepares 20", start.elapsed(), 100);
    let follower = app.clone();
    let end = tokio::spawn(async move { wait(&follower, APPLICATIONS, start).await });
    let (mut reads, mut changes) = (Vec::new(), Vec::new());
    while !end.is_finished() {
        let start = Instant::now();
        app.jobs().await.expect("the list");
        app.job(&on_screen).await.expect("the job");
        app.sheet(&on_screen).await.expect("its answers");
        reads.push(start.elapsed());
        changes.push(change_and_draw(&app, &on_screen, &lines, changes.len()).await);
        tokio::time::sleep(REST).await;
    }
    let (first, all) = end.await.expect("the end");
    budgets.time("one application", first, 1_000);
    budgets.time("20 applications", all, 20_000);
    let jobs = app.jobs().await.expect("the list").jobs;
    let failed = jobs.iter().filter(|row| row.failed.is_some()).count();
    budgets.check("applications without files", failed as u128, 0, "of 20");
    budgets.times(
        "meanwhile, the list, a job and its answers",
        reads,
        300,
        200,
    );
    budgets.times("meanwhile, a changed line on the page", changes, 600, 300);
}

/// Changes lines of a CV for a long time.
async fn preview(budgets: &mut Budgets) {
    let app = App::sample(&dossier(), None).await.expect("an app");
    app.save_setting(Setting::Design(lg_app::Design::ALL[0]))
        .await
        .expect("a design");
    let id = add(&app, POSTING).await;
    let lines = lines(&app, &id).await;
    let mut times = Vec::new();
    for turn in 0..CHANGES {
        times.push(change_and_draw(&app, &id, &lines, turn).await);
    }
    budgets.times("a changed line on the page", times, 500, 200);
}

/// The questions of the invented forms.
fn questions() -> Vec<Question> {
    let labeled: Vec<Labeled> = serde_json::from_str(QUESTIONS).expect("the questions");
    labeled
        .into_iter()
        .map(|asked| Question {
            input: if asked.options.is_empty() {
                Input::Text
            } else {
                Input::Choice
            },
            label: asked.label,
            options: asked.options,
            ..Question::default()
        })
        .collect()
}

/// Saves many jobs. Pasting each one would take minutes, so they go to the database.
async fn save_many(home: &Path, first: &str) {
    let store = store(home).await;
    let job = store
        .job(first)
        .await
        .expect("a job")
        .expect("the first one");
    let prepared = Life::default()
        .next(Event::Prepare)
        .and_then(|life| life.next(Event::Finish(None)))
        .expect("the life of a prepared application");
    let questions = questions();
    let all: Vec<SavedJob> = (1..SAVED)
        .map(|number| {
            let mut one = SavedJob {
                id: format!("j{number}"),
                posting: posting(number).into(),
                ..job.clone()
            };
            if number <= OPEN {
                one.life = prepared.clone();
                one.form = Form {
                    source: Source::Greenhouse,
                    questions: questions
                        .iter()
                        .cycle()
                        .skip(number % questions.len())
                        .take(ASKED)
                        .cloned()
                        .collect(),
                    ..Form::default()
                };
            }
            one
        })
        .collect();
    for jobs in all.chunks(TOGETHER) {
        let writes: Vec<Write<'_>> = jobs.iter().map(Write::Job).collect();
        store.write(&writes).await.expect("the jobs");
    }
    store.close().await;
}

/// Uses the list with thousands of jobs.
async fn many_jobs(budgets: &mut Budgets) {
    let home = home().await;
    let app = App::open(home.path()).await.expect("an app");
    let id = add(&app, &posting(0)).await;
    drop(app);
    save_many(home.path(), &id).await;

    let start = Instant::now();
    let app = App::open(home.path()).await.expect("an app");
    budgets.time("5,000 jobs: open the data", start.elapsed(), 500);
    let (mut list, mut today, mut job, mut change, mut paste) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for turn in 0..READS {
        let start = Instant::now();
        let count = app.jobs().await.expect("the list").jobs.len();
        list.push(start.elapsed());
        assert_eq!(count, SAVED + turn);

        let start = Instant::now();
        app.today().await.expect("the day");
        today.push(start.elapsed());

        let start = Instant::now();
        app.job(&id).await.expect("the job");
        job.push(start.elapsed());

        let title = JobChange::Write {
            field: Field::Title,
            text: format!("Other {turn}"),
        };
        let start = Instant::now();
        app.change_job(&id, &[title], None).await.expect("a change");
        change.push(start.elapsed());

        let start = Instant::now();
        add(&app, &posting(SAVED + turn)).await;
        paste.push(start.elapsed());
    }
    budgets.times("5,000 jobs: the list", list, 600, 300);
    budgets.times("5,000 jobs: the page of the day", today, 600, 250);
    budgets.times("5,000 jobs: open a job", job, 300, 200);
    budgets.times("5,000 jobs: change a job", change, 300, 200);
    budgets.times("5,000 jobs: paste a job", paste, 1_000, 300);
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if cfg!(debug_assertions) {
        println!("a debug build measures nothing: pnpm run measure");
        return ExitCode::SUCCESS;
    }
    let mut budgets = Budgets::default();
    preview(&mut budgets).await;
    prepare(&mut budgets).await;
    budgets.memory("the most memory without the window", 150);
    many_jobs(&mut budgets).await;
    if budgets.over == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
