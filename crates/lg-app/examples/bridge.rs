//! The core behind the interface in a browser, for development and tests. It reads one request in each line and
//! prints one answer in each line. Each page has its own app with an invented person, and nothing is kept.

use std::error::Error;
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use lg_app::{
    App, AppError, Change, Dossier, Failure, FileBytes, FileKind, JobChange, NewAnswer, NotKept,
    READ_FILE, SavedCv, Setting, read_file,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The most pages that are open at the same time. The oldest one is forgotten first.
const MOST_PAGES: usize = 32;
/// The invented people.
const PEOPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/people");

#[derive(Deserialize)]
struct Request {
    page: Page,
    #[serde(flatten)]
    command: Command,
}

/// Which app answers, and how it starts when the page is new.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    id: String,
    person: Option<String>,
    not_kept: Option<NotKept>,
}

/// The same names and fields as the commands of the desktop app.
#[derive(Deserialize)]
#[serde(tag = "command", content = "input", rename_all = "snake_case")]
enum Command {
    Preferences {},
    SaveSetting {
        setting: Setting,
    },
    Profile {},
    Change {
        changes: Vec<Change>,
        writing: Option<String>,
    },
    Jobs {},
    Job {
        id: String,
    },
    AddJob {
        text: String,
    },
    ChangeJob {
        id: String,
        changes: Vec<JobChange>,
        writing: Option<String>,
    },
    Answer {
        id: String,
        answer: NewAnswer,
    },
    Cv {
        id: String,
    },
    CvText {
        id: String,
        kind: FileKind,
    },
    SaveCv {
        id: String,
        kind: FileKind,
        #[serde(rename = "title")]
        _title: String,
    },
    RemoveJob {
        id: String,
    },
    Undo {},
    Redo {},
    Receive {
        name: String,
        data: FileBytes,
    },
}

/// What the page gets.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Answer {
    /// The command worked.
    Done(Value),
    /// The command failed as it can in the desktop app.
    Failed(Failure),
    /// The request makes no sense, so the interface has an error.
    Wrong(String),
}

impl Answer {
    fn of(answer: Result<impl Serialize, AppError>) -> Result<Self, Box<dyn Error>> {
        Ok(match answer {
            Ok(value) => Self::Done(serde_json::to_value(value)?),
            Err(error) => Self::Failed(error.into()),
        })
    }
}

async fn run(command: Command, app: &App) -> Result<Answer, Box<dyn Error>> {
    match command {
        Command::Preferences {} => Answer::of(app.preferences().await),
        Command::SaveSetting { setting } => Answer::of(app.save_setting(setting).await),
        Command::Profile {} => Answer::of(Ok(app.profile().await)),
        Command::Change { changes, writing } => {
            Answer::of(app.change(&changes, writing.as_deref()).await)
        }
        Command::Jobs {} => Answer::of(app.jobs().await),
        Command::Job { id } => Answer::of(app.job(&id).await),
        Command::AddJob { text } => Answer::of(app.add_job(&text).await),
        Command::ChangeJob {
            id,
            changes,
            writing,
        } => Answer::of(app.change_job(&id, &changes, writing.as_deref()).await),
        Command::Answer { id, answer } => Answer::of(app.answer(&id, answer).await),
        Command::Cv { id } => Answer::of(app.cv_view(&id).await),
        Command::CvText { id, kind } => Answer::of(app.cv_text(&id, kind).await),
        // A browser has no dialog, so the file is made and read, and goes nowhere.
        Command::SaveCv { id, kind, .. } => {
            Answer::of(app.cv_file(&id, kind).await.map(|file| SavedCv {
                revision: file.revision,
                name: file.name,
                difference: file.difference,
            }))
        }
        Command::RemoveJob { id } => Answer::of(app.remove_job(&id).await),
        Command::Undo {} => Answer::of(app.undo().await),
        Command::Redo {} => Answer::of(app.redo().await),
        Command::Receive { name, data } => Answer::of(app.receive(&name, data.as_ref()).await),
    }
}

async fn open(page: &Page) -> Result<App, Box<dyn Error>> {
    let mut dossier = Dossier::default();
    if let Some(person) = &page.person {
        if !person
            .chars()
            .all(|sign| sign.is_ascii_lowercase() || sign == '-')
        {
            return Err(format!("`{person}` is not the name of an invented person").into());
        }
        let file = std::fs::read(Path::new(PEOPLE).join(format!("{person}.json")))?;
        dossier.profile = serde_json::from_slice(&file)?;
    }
    Ok(App::sample(&dossier, page.not_kept).await?)
}

async fn answer(pages: &mut Vec<(String, App)>, line: &str) -> Result<Answer, Box<dyn Error>> {
    let Request { page, command } = serde_json::from_str(line)?;
    let app = if let Some((_, app)) = pages.iter().find(|(id, _)| *id == page.id) {
        app.clone()
    } else {
        let app = open(&page).await?;
        if pages.len() == MOST_PAGES {
            pages.remove(0);
        }
        pages.push((page.id, app.clone()));
        app
    };
    run(command, &app).await
}

async fn serve() -> std::io::Result<()> {
    let mut pages = Vec::new();
    let mut output = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let answer = answer(&mut pages, &line?)
            .await
            .unwrap_or_else(|error| Answer::Wrong(error.to_string()));
        serde_json::to_writer(&mut output, &answer)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // The core starts this program again to read a file.
    if std::env::args()
        .nth(1)
        .is_some_and(|argument| argument == READ_FILE)
    {
        return read_file();
    }
    match serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("The core of the browser stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
