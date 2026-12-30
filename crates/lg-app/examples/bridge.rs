//! The core behind the interface in a browser, for development and tests. It reads one request in each line, with a
//! number before it, and prints one answer in each line with the number of its request. Several requests can wait at the
//! same time. Each page has its own app with an invented person, and nothing is kept.

use std::error::Error;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};

use lg_app::{
    App, AppError, Browser, Change, Computer, Connector, CvFile, Dossier, Failure, FileBytes,
    FileKind, FormData, FoundJob, Happened, HelpAsk, Id, JobChange, JobFilter, JournalChange,
    Language, LetterChange, LibraryChange, NewAnswer, NewServer, NewTruth, NotKept, Opener,
    READ_FILE, Remind, RemoteSearch, Reply, SavedCv, Setting, Target, read_file,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tempfile::TempDir;
use tokio::sync::mpsc;
use tokio::task::JoinSet;

mod models;
mod sites;

use sites::Invented;

type AnyError = Box<dyn Error + Send + Sync>;

/// The most pages that are open at the same time. The oldest one is forgotten first.
const MOST_PAGES: usize = 32;
/// The file of the backup in the folder of a page.
const BACKUP: &str = "backup.sqlite";
/// The invented people.
const PEOPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/people");

/// An extension with nothing in it.
const EXTENSION: &[(&str, &[u8])] = &[("manifest.json", br#"{"name": "Labor Grimoire"}"#)];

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
    ReadLink {
        text: String,
    },
    AddFound {
        found: FoundJob,
    },
    Find {
        filter: JobFilter,
    },
    SearchCompanies {
        text: String,
        country: Option<String>,
    },
    LocalCompanies {
        country: String,
        most: usize,
    },
    Follow {
        board: String,
    },
    Unfollow {
        board: String,
    },
    CheckCompany {
        board: String,
    },
    ReadOpening {
        board: String,
        id: String,
    },
    SearchRemote {
        search: RemoteSearch,
    },
    OpenPage {
        address: String,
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
    Happen {
        ids: Vec<Id>,
        happened: Happened,
    },
    Remind {
        id: String,
        remind: Remind,
    },
    Files {
        id: String,
    },
    Extension {},
    ConnectBrowsers {},
    ShowExtension {},
    ShowFiles {
        id: String,
    },
    OpenAddress {
        id: String,
    },
    Progress {
        since: usize,
    },
    Sheet {
        id: String,
    },
    Reply {
        targets: Vec<Target>,
        reply: Reply,
        writing: Option<String>,
    },
    ChooseCountry {
        id: String,
        country: Option<String>,
    },
    Today {},
    Library {
        language: Language,
    },
    ChangeLibrary {
        change: LibraryChange,
        language: Language,
        writing: Option<String>,
    },
    Sent {
        id: String,
    },
    Journal {
        id: String,
    },
    ChangeJournal {
        id: String,
        change: JournalChange,
        writing: Option<String>,
    },
    Letter {
        id: String,
    },
    ChangeLetter {
        id: String,
        change: LetterChange,
        writing: Option<String>,
    },
    AskHelp {
        ask: HelpAsk,
        language: Language,
    },
    ReadHelp {
        id: String,
        answer: String,
    },
    LookHelp {
        id: String,
        index: usize,
        text: String,
    },
    UseHelp {
        id: String,
        index: usize,
        text: String,
    },
    AffirmHelp {
        id: String,
        index: usize,
        text: String,
        truth: NewTruth,
    },
    Server {},
    ConnectServer {
        server: NewServer,
    },
    ServerModels {},
    ChooseModel {
        id: String,
    },
    DisconnectServer {},
    SendHelp {
        id: String,
        address: String,
        model: String,
    },
    StopHelp {
        id: String,
    },
    EndHelp {
        id: String,
    },
    SaveLetter {
        id: String,
        kind: FileKind,
        #[serde(rename = "title")]
        _title: String,
    },
    SaveTable {
        language: Language,
        #[serde(rename = "title")]
        _title: String,
    },
    /// A browser has no dialog, so the backup goes to the folder of the page, and comes back from there.
    SaveBackup {
        #[serde(rename = "title")]
        _title: String,
    },
    ChooseBackup {
        #[serde(rename = "title")]
        _title: String,
    },
    LeaveBackup {},
    About {},
    Restore {},
    DeleteEverything {},
    /// The interface never sends it. A test does, in the place of the extension.
    ReceiveForm {
        id: String,
        data: FormData,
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
    fn of(answer: Result<impl Serialize, AppError>) -> Result<Self, AnyError> {
        Ok(match answer {
            Ok(value) => Self::Done(serde_json::to_value(value)?),
            Err(error) => Self::Failed(error.into()),
        })
    }
}

/// What the interface learns about a file after it is saved.
fn saved(file: CvFile) -> SavedCv {
    SavedCv {
        revision: file.revision,
        name: file.name,
        difference: file.difference,
    }
}

/// Tells an error of the app in a document.
fn report(error: &AppError) {
    eprintln!("The documents: {error}");
}

async fn run(command: Command, app: &App, folder: &Path) -> Result<Answer, AnyError> {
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
        Command::ReadLink { text } => Answer::of(app.read_link(&text).await),
        Command::AddFound { found } => Answer::of(app.add_found(&found).await),
        Command::Find { filter } => Answer::of(app.find(&filter).await),
        Command::SearchCompanies { text, country } => {
            Answer::of(app.search_companies(&text, country.as_deref()).await)
        }
        Command::LocalCompanies { country, most } => {
            Answer::of(app.local_companies(&country, most).await)
        }
        Command::Follow { board } => Answer::of(app.follow(&board).await),
        Command::Unfollow { board } => Answer::of(app.unfollow(&board).await),
        Command::CheckCompany { board } => Answer::of(app.check_company(&board).await),
        Command::ReadOpening { board, id } => Answer::of(app.read_opening(&board, &id).await),
        Command::SearchRemote { search } => Answer::of(app.search_remote(search).await),
        Command::OpenPage { address } => Answer::of(app.open_page(&address).await),
        Command::ChangeJob {
            id,
            changes,
            writing,
        } => Answer::of(app.change_job(&id, &changes, writing.as_deref()).await),
        Command::Answer { id, answer } => Answer::of(app.answer(&id, answer).await),
        Command::Cv { id } => Answer::of(app.cv_view(&id).await),
        Command::CvText { id, kind } => Answer::of(app.cv_text(&id, kind).await),
        // A browser has no dialog, so the file is made and read, and goes nowhere.
        Command::SaveCv { id, kind, .. } => Answer::of(app.cv_file(&id, kind).await.map(saved)),
        Command::Happen { ids, happened } => Answer::of(app.happen(&ids, happened).await),
        Command::Remind { id, remind } => Answer::of(app.remind(&id, remind).await),
        Command::Files { id } => Answer::of(app.files(&id, report).await),
        Command::ShowFiles { id } => Answer::of(app.show_files(&id, report).await),
        Command::OpenAddress { id } => Answer::of(app.open_address(&id).await),
        Command::Progress { since } => Answer::of(app.progress(since).await),
        Command::Extension {} => Answer::of(app.extension().await),
        Command::ConnectBrowsers {} => Answer::of(app.connect_browsers().await),
        Command::ShowExtension {} => Answer::of(app.show_extension().await),
        Command::Sheet { id } => Answer::of(app.sheet(&id).await),
        Command::Reply {
            targets,
            reply,
            writing,
        } => Answer::of(app.reply(&targets, &reply, writing.as_deref()).await),
        Command::ChooseCountry { id, country } => {
            Answer::of(app.choose_country(&id, country).await)
        }
        Command::Today {} => Answer::of(app.today().await),
        Command::Library { language } => Answer::of(Ok(app.library(language).await)),
        Command::ChangeLibrary {
            change,
            language,
            writing,
        } => Answer::of(
            app.change_library(change, language, writing.as_deref())
                .await,
        ),
        Command::Sent { id } => Answer::of(app.sent(&id).await),
        Command::Journal { id } => Answer::of(app.journal(&id).await),
        Command::ChangeJournal {
            id,
            change,
            writing,
        } => Answer::of(app.change_journal(&id, change, writing.as_deref()).await),
        Command::Letter { id } => Answer::of(app.letter(&id).await),
        Command::ChangeLetter {
            id,
            change,
            writing,
        } => Answer::of(app.change_letter(&id, change, writing.as_deref()).await),
        Command::AskHelp { ask, language } => Answer::of(app.ask_help(ask, language).await),
        Command::ReadHelp { id, answer } => Answer::of(app.read_help(&id, &answer).await),
        Command::LookHelp { id, index, text } => Answer::of(app.look_help(&id, index, &text).await),
        Command::UseHelp { id, index, text } => Answer::of(app.use_help(&id, index, &text).await),
        Command::AffirmHelp {
            id,
            index,
            text,
            truth,
        } => Answer::of(app.affirm_help(&id, index, &text, truth).await),
        Command::Server {} => Answer::of(app.server().await),
        Command::ConnectServer { server } => Answer::of(app.connect_server(server).await),
        Command::ServerModels {} => Answer::of(app.server_models().await),
        Command::ChooseModel { id } => Answer::of(app.choose_model(&id).await),
        Command::DisconnectServer {} => Answer::of(app.disconnect_server().await),
        Command::SendHelp { id, address, model } => {
            Answer::of(app.send_help(&id, &address, &model).await)
        }
        Command::StopHelp { id } => {
            app.stop_help(&id).await;
            Answer::of(Ok(()))
        }
        Command::EndHelp { id } => {
            app.end_help(&id).await;
            Answer::of(Ok(()))
        }
        Command::SaveLetter { id, kind, .. } => {
            Answer::of(app.letter_file(&id, kind).await.map(saved))
        }
        Command::SaveTable { language, .. } => {
            Answer::of(app.table(language).await.map(|table| table.name))
        }
        Command::SaveBackup { .. } => {
            let saved = app.save_backup(&folder.join(BACKUP)).await;
            Answer::of(saved.map(|()| app.backup_name()))
        }
        Command::ChooseBackup { .. } => Answer::of(app.choose_backup(&folder.join(BACKUP)).await),
        Command::LeaveBackup {} => {
            app.leave_backup().await;
            Answer::of(Ok(()))
        }
        Command::About {} => Answer::of(Ok(app.about())),
        Command::Restore {} => Answer::of(app.restore().await),
        Command::DeleteEverything {} => Answer::of(app.delete_everything().await),
        Command::ReceiveForm { id, data } => Answer::of(app.receive_form(&id, data).await),
        Command::RemoveJob { id } => Answer::of(app.remove_job(&id).await),
        Command::Undo {} => Answer::of(app.undo().await),
        Command::Redo {} => Answer::of(app.redo().await),
        Command::Receive { name, data } => Answer::of(app.receive(&name, data.as_ref()).await),
    }
}

/// Opens the app of a page, with a folder of its own.
async fn open(page: &Page) -> Result<(App, TempDir), AnyError> {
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
    // A page of a browser cannot open a program, and an invented address leads nowhere.
    let app = App::sample(&dossier, page.not_kept).await?;
    let app = app
        .opening_with(Opener::with(|_| Ok(None)))
        .asking(Arc::new(Invented::read()?))
        .asking_models(Arc::new(models::Invented));
    let folder = tempfile::tempdir()?;
    if page.not_kept.is_some() {
        return Ok((app, folder));
    }
    if let Some(desk) = DESK.get() {
        return Ok((app.connecting_with(desk.connector()?), folder));
    }
    let app = app.connecting_with(connector(folder.path())?);
    Ok((app, folder))
}

/// Connects invented browsers with an invented program, all of them inside of a folder.
fn connector(folder: &Path) -> io::Result<Connector> {
    let computer = Computer::invented(folder);
    for browser in [Browser::Chrome, Browser::Brave] {
        computer.invent(browser)?;
    }
    let program = folder.join("program");
    std::fs::write(&program, "")?;
    let data = folder.join("data");
    Ok(Connector::new(EXTENSION, program, data, computer))
}

/// A real extension and a real program for a real browser, instead of the invented ones. The program gets them as
/// `--desk <folder> <extension> <program>`, and then it has only one page.
struct Desk {
    /// Where the browsers keep their settings, and the app its data.
    folder: PathBuf,
    files: Vec<(&'static str, &'static [u8])>,
    program: PathBuf,
}

static DESK: OnceLock<Desk> = OnceLock::new();

impl Desk {
    fn read(mut arguments: impl Iterator<Item = String>) -> Result<Self, AnyError> {
        let mut next = || arguments.next().ok_or("the desk needs three paths");
        let (folder, extension, program) = (next()?, next()?, next()?);
        let mut files = Vec::new();
        read_files(Path::new(&extension), "", &mut files)?;
        Ok(Self {
            folder: folder.into(),
            files,
            program: program.into(),
        })
    }

    fn data(&self) -> PathBuf {
        self.folder.join("data")
    }

    fn connector(&'static self) -> io::Result<Connector> {
        let computer = Computer::invented(&self.folder);
        computer.invent(Browser::Chromium)?;
        let program = self.program.clone();
        Ok(Connector::new(&self.files, program, self.data(), computer))
    }
}

/// Reads the files below a folder. The app has them for its whole life, and so does this program.
fn read_files(
    folder: &Path,
    before: &str,
    files: &mut Vec<(&'static str, &'static [u8])>,
) -> Result<(), AnyError> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = format!("{before}{}", name.to_str().ok_or("a strange name")?);
        if entry.file_type()?.is_dir() {
            read_files(&entry.path(), &format!("{name}/"), files)?;
        } else {
            files.push((name.leak(), std::fs::read(entry.path())?.leak()));
        }
    }
    Ok(())
}

/// A page that is open. Its work ends with it.
struct Open {
    id: String,
    app: App,
    work: JoinSet<()>,
    /// Its invented browsers and its backup. The folder goes away with the page.
    folder: TempDir,
}

/// Finds the app of a page, or opens it.
async fn find<'a>(pages: &'a mut Vec<Open>, page: &Page) -> Result<&'a mut Open, AnyError> {
    let place = if let Some(place) = pages.iter().position(|open| open.id == page.id) {
        place
    } else {
        if DESK.get().is_some() && !pages.is_empty() {
            return Err("a desk has one page".into());
        }
        let (app, folder) = open(page).await?;
        if pages.len() == MOST_PAGES {
            pages.remove(0);
        }
        let mut work = JoinSet::new();
        if let Some(desk) = DESK.get() {
            let app = app.clone();
            work.spawn(async move {
                let data = desk.data();
                let end = app.open_door(&data, || (), |error| eprintln!("{error}"));
                if let Err(error) = end.await {
                    eprintln!("The door is closed: {error}");
                }
            });
        }
        let worker = app.clone();
        work.spawn(async move {
            worker.work(report).await;
        });
        pages.push(Open {
            id: page.id.clone(),
            app,
            folder,
            work,
        });
        pages.len() - 1
    };
    Ok(&mut pages[place])
}

fn print(number: &str, answer: Result<Answer, AnyError>) {
    let answer = answer.unwrap_or_else(|error| Answer::Wrong(error.to_string()));
    match serde_json::to_string(&answer) {
        Ok(answer) => println!("{number} {answer}"),
        Err(error) => eprintln!("An answer cannot be written: {error}"),
    }
}

/// Starts the work of one request, in the order of the requests.
async fn start(
    pages: &mut Vec<Open>,
    number: String,
    request: &str,
) -> Result<(), (String, AnyError)> {
    let Request { page, command } = match serde_json::from_str(request) {
        Ok(request) => request,
        Err(error) => return Err((number, error.into())),
    };
    let page = match find(pages, &page).await {
        Ok(page) => page,
        Err(error) => return Err((number, error)),
    };
    while page.work.try_join_next().is_some() {}
    let app = page.app.clone();
    let folder = page.folder.path().to_owned();
    page.work.spawn(async move {
        print(&number, run(command, &app, &folder).await);
    });
    Ok(())
}

async fn serve() -> io::Result<()> {
    let (sender, mut lines) = mpsc::unbounded_channel();
    // Reading waits for the next request, and the others go on meanwhile.
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let is_over = line.is_err();
            if sender.send(line).is_err() || is_over {
                break;
            }
        }
    });
    let mut pages = Vec::new();
    while let Some(line) = lines.recv().await {
        let line = line?;
        let Some((number, request)) = line.split_once(' ') else {
            return Err(io::Error::other("a request has no number"));
        };
        if let Err((number, error)) = start(&mut pages, number.to_owned(), request).await {
            print(&number, Err(error));
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // The core starts this program again to read a file.
    let mut arguments = std::env::args().skip(1);
    let desk = match arguments.next().as_deref() {
        Some(READ_FILE) => return read_file(),
        Some("--desk") => Desk::read(arguments).map(|desk| drop(DESK.set(desk))),
        Some(other) => Err(format!("`{other}` is not known").into()),
        None => Ok(()),
    };
    let served = match desk {
        Ok(()) => serve().await.map_err(AnyError::from),
        Err(error) => Err(error),
    };
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("The core of the browser stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
