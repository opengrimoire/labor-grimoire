//! Measures the CV of each labeled job, after it fits on its page.
//! `cargo run --release --example measure_cv -- <folder with jobs/ and labels/> <folder with people/>`
//!
//! It prints only totals, so it can run on the jobs that nobody may read.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use lg_app::{App, Dossier, JobChange};
use lg_document::{docx, pdf, read_back};
use lg_jobs::plan::Decision;
use serde::Deserialize;

#[derive(Deserialize)]
struct Label {
    job: String,
    person: String,
    facts: Facts,
}

#[derive(Deserialize)]
struct Facts {
    must: Vec<String>,
}

fn middle_and_longest(mut times: Vec<Duration>) -> String {
    times.sort();
    let middle = times.get(times.len() / 2).copied().unwrap_or_default();
    let longest = times.last().copied().unwrap_or_default();
    format!(
        "{} ms, longest {} ms",
        middle.as_millis(),
        longest.as_millis()
    )
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().ok_or("the folder of jobs is missing")?;
    let people = arguments.next().ok_or("the folder of people is missing")?;
    let mut paths: Vec<_> = fs::read_dir(Path::new(&folder).join("labels"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    let (mut must, mut shown, mut lines, mut longer) = (0, 0, 0, 0);
    let (mut prepared, mut opened, mut changed) = (Vec::new(), Vec::new(), Vec::new());
    for path in &paths {
        let label: Label = serde_json::from_slice(&fs::read(path)?)?;
        let person = Path::new(&people).join(format!("{}.json", label.person));
        let dossier = Dossier {
            profile: serde_json::from_slice(&fs::read(person)?)?,
            ..Dossier::default()
        };
        let text = fs::read_to_string(
            Path::new(&folder)
                .join("jobs")
                .join(format!("{}.txt", label.job)),
        )?;
        let app = App::sample(&dossier, None).await?;

        let start = Instant::now();
        let id = app.add_job(&text).await?.view.row.id;
        let cv = app.cv(&id).await?;
        for file in [pdf::write(&cv.document)?.bytes, docx::write(&cv.document)?] {
            let (_, difference) = read_back::compare(&cv.document, &file)?;
            if difference.is_some() {
                return Err(format!("{} does not read back", label.job).into());
            }
        }
        prepared.push(start.elapsed());

        let start = Instant::now();
        app.job(&id).await?;
        opened.push(start.elapsed());

        let chosen: BTreeSet<&String> = cv.choices.iter().map(|choice| &choice.id).collect();
        must += label.facts.must.len();
        shown += label
            .facts
            .must
            .iter()
            .filter(|id| chosen.contains(id))
            .count();
        lines += cv.choices.len();
        longer += usize::from(cv.is_longer);

        let last = cv.choices.last().ok_or("an empty CV")?.id.clone();
        let start = Instant::now();
        let change = JobChange::Decide {
            id: last,
            decision: Decision::LeaveOut,
        };
        app.change_job(&id, &[change], None).await?;
        app.cv(&id).await?;
        changed.push(start.elapsed());
    }
    println!(
        "jobs {}, must {must}, in the CV {shown}, lines {lines}, longer than a page {longer}",
        paths.len()
    );
    println!(
        "paste, choose, write and read back: {}",
        middle_and_longest(prepared)
    );
    println!("open the job: {}", middle_and_longest(opened));
    println!("one change and the new CV: {}", middle_and_longest(changed));
    Ok(())
}
