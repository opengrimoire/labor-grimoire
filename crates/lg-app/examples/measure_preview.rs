//! Measures how long a CV takes to change on the screen, and the memory after many changes.
//! `cargo run --release -p lg-app --example measure_preview -- <posting.txt> <person.json> <changes>`

use std::error::Error;
use std::fs;
use std::time::Instant;

use lg_app::{App, Dossier, JobChange};
use lg_document::image;
use lg_jobs::plan::Decision;

/// The memory of this program in megabytes, where the system tells it as Linux does.
fn memory() -> Option<usize> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    line.split_whitespace()
        .nth(1)?
        .parse::<usize>()
        .ok()
        .map(|kilobytes| kilobytes / 1024)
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
    let changes: usize = next()?.parse()?;
    let app = App::sample(&dossier, None).await?;
    let id = app.add_job(&posting).await?.view.row.id;
    println!("before: {:?} MB", memory());
    let start = Instant::now();
    let cv = app.cv(&id).await?;
    let pages = image::draw(&cv.document)?;
    let size: usize = pages.iter().map(|page| page.svg.len()).sum();
    println!(
        "first: {} ms, {} KB of SVG, {:?} MB",
        start.elapsed().as_millis(),
        size / 1024,
        memory()
    );
    let mut times = Vec::new();
    for turn in 0..changes {
        let choice = &cv.choices[turn / 2 % cv.choices.len()];
        let decision = if turn % 2 == 0 {
            Decision::LeaveOut
        } else {
            Decision::Automatic
        };
        let change = JobChange::Decide {
            id: choice.id.clone(),
            decision,
        };
        let start = Instant::now();
        app.change_job(&id, &[change], None).await?;
        let cv = app.cv(&id).await?;
        image::draw(&cv.document)?;
        times.push(start.elapsed());
        if (turn + 1) % 50 == 0 {
            println!("after {} changes: {:?} MB", turn + 1, memory());
        }
    }
    times.sort();
    println!(
        "a change: middle {} ms, 95% {} ms, longest {} ms",
        times[times.len() / 2].as_millis(),
        times[times.len() * 95 / 100].as_millis(),
        times[times.len() - 1].as_millis()
    );
    Ok(())
}
