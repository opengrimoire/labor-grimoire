//! Measures the pages that read every job, with many of them saved.
//! `cargo run --release -p lg-app --example measure_list -- <posting.txt> <person.json> <jobs> <open applications> <questions.json>`

use std::error::Error;
use std::fs;
use std::future::Future;
use std::time::Instant;

use lg_app::{App, AppError, Change, Happened, JobChange, Language};
use lg_core::dossier::Detail;
use lg_core::life::{Event, Life};
use lg_core::profile::Profile;
use lg_forms::form::{Form, Source};
use lg_forms::kind::{Input, Question};
use lg_store::{SavedJob, Store, Write};

/// The most characters of a title that come from the posting.
const TITLE: usize = 60;
/// How many jobs one transaction writes.
const TOGETHER: usize = 500;
/// How many questions the form of an open application has.
const QUESTIONS: usize = 20;

/// The part of a labeled question that a form has.
#[derive(serde::Deserialize)]
struct Labeled {
    label: String,
    options: Vec<String>,
}

/// Does the same twice, because the first time can be slower, and prints both times.
async fn twice<T, F>(name: &str, mut work: impl FnMut(usize) -> F) -> Result<(), AppError>
where
    F: Future<Output = Result<T, AppError>>,
{
    let mut times = Vec::new();
    for turn in 0..2 {
        let start = Instant::now();
        work(turn).await?;
        times.push(start.elapsed().as_millis());
    }
    println!("{name}: {} ms, then {} ms", times[0], times[1]);
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let mut next = || arguments.next().ok_or("an argument is missing");
    let posting = fs::read_to_string(next()?)?;
    let profile: Profile = serde_json::from_slice(&fs::read(next()?)?)?;
    let count: usize = next()?.parse()?;
    let open: usize = next()?.parse()?;
    let labeled: Vec<Labeled> = serde_json::from_slice(&fs::read(next()?)?)?;
    let questions: Vec<Question> = labeled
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
        .collect();
    let folder = tempfile::tempdir()?;
    let title: String = posting.trim().chars().take(TITLE).collect();
    let text = |number: usize| format!("{title} {number}\n{posting}");

    let app = App::open(folder.path()).await?;
    let person = [
        (Detail::Name, &profile.person.name),
        (Detail::Email, &profile.person.email),
        (Detail::Place, &profile.person.place),
        (Detail::Country, &profile.person.country),
    ]
    .map(|(detail, text)| Change::WriteDetail {
        detail,
        text: text.clone(),
    });
    app.change(&person, None).await?;
    let first = app.add_job(&text(0)).await?.view.row.id;
    drop(app);

    // Pasting each job would take minutes, and so would the documents, which no page of this measurement reads.
    let done = Life::default()
        .next(Event::Prepare)
        .and_then(|life| life.next(Event::Finish(None)))
        .map_err(|_| "an application cannot end")?;
    let mut files = fs::read_dir(folder.path())?.filter_map(Result::ok);
    let database = files
        .find(|file| file.path().extension().is_some_and(|end| end == "sqlite"))
        .ok_or("the app has no database")?;
    let store = Store::open(&database.path()).await?;
    let job = store.job(&first).await?.ok_or("the first job is gone")?;
    let all: Vec<SavedJob> = (1..count)
        .map(|number| SavedJob {
            id: format!("j{number}"),
            posting: text(number).trim().into(),
            life: if number <= open {
                done.clone()
            } else {
                Life::default()
            },
            form: if number <= open {
                Form {
                    source: Source::Greenhouse,
                    questions: questions
                        .iter()
                        .cycle()
                        .skip(number % questions.len())
                        .take(QUESTIONS)
                        .cloned()
                        .collect(),
                    ..Form::default()
                }
            } else {
                Form::default()
            },
            ..job.clone()
        })
        .collect();
    for jobs in all.chunks(TOGETHER) {
        let writes: Vec<Write<'_>> = jobs.iter().map(Write::Job).collect();
        store.write(&writes).await?;
    }
    store.close().await;
    // Otherwise the first writes would wait for the ones of the preparation.
    fs::File::open(database.path())?.sync_all()?;

    let app = App::open(folder.path()).await?;
    println!(
        "{} jobs, {} open questions",
        app.jobs().await?.jobs.len(),
        app.waiting().await?.questions.len()
    );
    let (app, first) = (&app, first.as_str());
    twice("list", |_| app.jobs()).await?;
    twice("open questions", |_| app.waiting()).await?;
    twice("open a job", |_| app.job(first)).await?;
    twice("change a job", |turn| async move {
        let title = JobChange::Write {
            field: lg_jobs::job::Field::Title,
            text: format!("Other {turn}"),
        };
        app.change_job(first, &[title], None).await
    })
    .await?;
    let text = &text;
    twice("paste a job", |turn| async move {
        app.add_job(&text(count + turn)).await
    })
    .await?;
    twice("open a form", |_| app.sheet(first)).await?;
    twice("saved answers", |_| async {
        Ok(app.library(Language::Es).await)
    })
    .await?;
    twice("one is sent", |turn| async move {
        let id = format!("j{}", turn + 1);
        app.happen(&[id], Happened::Send { on: None }).await
    })
    .await?;
    Ok(())
}
