//! Measures how long many applications take to prepare, and how long the interface waits for an answer meanwhile.
//! `cargo run --release -p lg-app --example measure_prepare -- <posting.txt> <person.json> <jobs>`

use std::error::Error;
use std::fs;
use std::time::{Duration, Instant};

use lg_app::{App, Dossier, Happened, JobChange};
use lg_document::image;
use lg_jobs::plan::Decision;
use lg_store::{Store, Write};

/// The most characters of a title that come from the posting.
const TITLE: usize = 60;
/// How long the person does nothing between two looks at the app.
const REST: Duration = Duration::from_millis(50);

/// What the system says about the memory of this program in megabytes, where it tells it as Linux does.
fn memory(name: &str) -> Option<usize> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with(name))?;
    line.split_whitespace()
        .nth(1)?
        .parse::<usize>()
        .ok()
        .map(|kilobytes| kilobytes / 1024)
}

/// The times of one thing that the interface asks for.
struct Times {
    name: &'static str,
    all: Vec<Duration>,
}

impl Times {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            all: Vec::new(),
        }
    }

    fn print(&mut self) {
        self.all.sort();
        let Some(longest) = self.all.last() else {
            println!("{}: never asked", self.name);
            return;
        };
        println!(
            "{}: {} times, middle {} ms, 95% {} ms, longest {} ms",
            self.name,
            self.all.len(),
            self.all[self.all.len() / 2].as_millis(),
            self.all[self.all.len() * 95 / 100].as_millis(),
            longest.as_millis()
        );
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let mut next = || arguments.next().ok_or("an argument is missing");
    let posting = fs::read_to_string(next()?)?;
    let dossier = Dossier {
        profile: serde_json::from_slice(&fs::read(next()?)?)?,
        ..Dossier::default()
    };
    let count: usize = next()?.parse()?;
    let title: String = posting.trim().chars().take(TITLE).collect();

    // The files go to a real folder, as in the app of a person.
    let folder = tempfile::tempdir()?;
    drop(App::open(folder.path()).await?);
    let mut files = fs::read_dir(folder.path())?.filter_map(Result::ok);
    let database = files
        .find(|file| file.path().extension().is_some_and(|end| end == "sqlite"))
        .ok_or("the app has no database")?;
    let store = Store::open(&database.path()).await?;
    store.write(&[Write::Dossier(&dossier)]).await?;
    store.close().await;

    let app = App::open(folder.path()).await?;
    let mut ids = Vec::new();
    // The last one stays open on the screen, and is not prepared.
    for number in 0..=count {
        let text = format!("{title} {number}\n{posting}");
        ids.push(app.add_job(&text).await?.view.row.id);
    }
    let on_screen = ids.pop().ok_or("there is no job")?;
    let choices = app.cv(&on_screen).await?.choices;
    println!("before: {:?} MB", memory("VmRSS:"));

    let worker = app.clone();
    tokio::spawn(async move { worker.work(|error| eprintln!("{error}")).await });
    let start = Instant::now();
    app.happen(&ids, Happened::Prepare).await?;
    println!("the button: {} ms", start.elapsed().as_millis());

    let follower = app.clone();
    let end = tokio::spawn(async move {
        let (mut number, mut first) = (0, None);
        while number < count {
            number = follower.progress(number).await?.number;
            first.get_or_insert(start.elapsed());
        }
        Ok::<_, lg_app::AppError>((first, start.elapsed()))
    });
    let mut list = Times::new("list");
    let mut job = Times::new("open a job");
    let mut sheet = Times::new("open its answers");
    let mut change = Times::new("change a job and draw its CV");
    let mut turn = 0;
    while !end.is_finished() {
        let start = Instant::now();
        app.jobs().await?;
        list.all.push(start.elapsed());

        let start = Instant::now();
        app.job(&on_screen).await?;
        job.all.push(start.elapsed());

        let start = Instant::now();
        app.sheet(&on_screen).await?;
        sheet.all.push(start.elapsed());

        let decide = JobChange::Decide {
            id: choices[turn / 2 % choices.len()].id.clone(),
            decision: if turn % 2 == 0 {
                Decision::LeaveOut
            } else {
                Decision::Automatic
            },
        };
        let start = Instant::now();
        app.change_job(&on_screen, &[decide], None).await?;
        image::draw(&app.cv(&on_screen).await?.document)?;
        change.all.push(start.elapsed());
        turn += 1;
        tokio::time::sleep(REST).await;
    }
    let (first, all) = end.await??;
    println!(
        "first of {count}: {} ms, all: {} ms",
        first.unwrap_or_default().as_millis(),
        all.as_millis()
    );
    let failed = app
        .jobs()
        .await?
        .jobs
        .iter()
        .filter(|row| row.failed.is_some())
        .count();
    println!("without files: {failed}");
    for times in [&mut list, &mut job, &mut sheet, &mut change] {
        times.print();
    }
    println!(
        "after: {:?} MB, highest {:?} MB",
        memory("VmRSS:"),
        memory("VmHWM:")
    );
    Ok(())
}
