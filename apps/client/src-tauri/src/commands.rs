//! Commands that the interface can call. Each one only reads its input and calls a crate.

use lg_app::{
    About, AddedJob, App, AppError, BackupView, Change, CompanyOffer, CvText, CvView,
    ExtensionView, Failure, FileBytes, FileKind, FilesView, FindView, FoundJob, Happened, Help,
    HelpAsk, HelpMark, HelpStep, Id, JobChange, JobFilter, JobView, JobsView, JournalChange,
    JournalView, Language, Left, LetterChange, LetterView, LibraryChange, LibraryView, LinkedJob,
    LocalCompanies, ModelView, Moved, NewAnswer, NewServer, NewTruth, Preferences, ProfileView,
    Progress, Proposal, Received, Remind, RemoteSearch, RemoteView, Reply, Rows, SavedCv, SentView,
    ServerStep, ServerView, Setting, SheetView, Steps, Target, TodayView,
};
use serde::Serialize;
use tauri::{AppHandle, State};
use thiserror::Error;

use crate::{save, window};

/// Why a command failed. The interface has a text for each kind.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CommandError {
    /// The window did not follow a request.
    #[error("the window cannot be changed: {0}")]
    Window(String),
    /// The app did not do it.
    #[error(transparent)]
    #[serde(untagged)]
    App(Failure),
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        Self::App(error.into())
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        Self::Window(error.to_string())
    }
}

/// Reads the choices of the user.
#[tauri::command]
pub async fn preferences(app: State<'_, App>) -> Result<Preferences, CommandError> {
    Ok(app.preferences().await?)
}

/// Stores one choice, and gives the title bar its theme.
#[tauri::command]
pub async fn save_setting(
    handle: AppHandle,
    app: State<'_, App>,
    setting: Setting,
) -> Result<(), CommandError> {
    if let Setting::Theme(theme) = setting {
        window::set_theme(&handle, theme)?;
    }
    Ok(app.save_setting(setting).await?)
}

/// Reads the profile.
#[tauri::command]
pub async fn profile(app: State<'_, App>) -> Result<ProfileView, CommandError> {
    Ok(app.profile().await)
}

/// Changes the profile. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change(
    app: State<'_, App>,
    changes: Vec<Change>,
    writing: Option<String>,
) -> Result<ProfileView, CommandError> {
    Ok(app.change(&changes, writing.as_deref()).await?)
}

/// Brings the facts of a file or of a pasted text into the profile.
#[tauri::command]
pub async fn receive(
    app: State<'_, App>,
    name: String,
    data: FileBytes,
) -> Result<Received, CommandError> {
    Ok(app.receive(&name, data.as_ref()).await?)
}

/// Reads the list of the jobs.
#[tauri::command]
pub async fn jobs(app: State<'_, App>) -> Result<JobsView, CommandError> {
    Ok(app.jobs().await?)
}

/// Reads one job.
#[tauri::command]
pub async fn job(app: State<'_, App>, id: String) -> Result<JobView, CommandError> {
    Ok(app.job(&id).await?)
}

/// Saves the text of a posting as a job.
#[tauri::command]
pub async fn add_job(app: State<'_, App>, text: String) -> Result<AddedJob, CommandError> {
    Ok(app.add_job(&text).await?)
}

/// Reads the job of a link from its site. It saves nothing.
#[tauri::command]
pub async fn read_link(app: State<'_, App>, text: String) -> Result<LinkedJob, CommandError> {
    Ok(app.read_link(&text).await?)
}

/// Saves the job of a page.
#[tauri::command]
pub async fn add_found(app: State<'_, App>, found: FoundJob) -> Result<AddedJob, CommandError> {
    Ok(app.add_found(&found).await?)
}

/// The jobs of the companies that the person follows. The person sees them now.
#[tauri::command]
pub async fn find(app: State<'_, App>, filter: JobFilter) -> Result<FindView, CommandError> {
    Ok(app.find(&filter).await?)
}

/// Companies that the person can follow, by their name or a link of their jobs. No site is asked.
#[tauri::command]
pub async fn search_companies(
    app: State<'_, App>,
    text: String,
    country: Option<String>,
) -> Result<Vec<CompanyOffer>, CommandError> {
    Ok(app.search_companies(&text, country.as_deref()).await?)
}

/// Companies that had open jobs in a country. No site is asked.
#[tauri::command]
pub async fn local_companies(
    app: State<'_, App>,
    country: String,
    most: usize,
) -> Result<LocalCompanies, CommandError> {
    Ok(app.local_companies(&country, most).await?)
}

/// Starts to follow a company.
#[tauri::command]
pub async fn follow(app: State<'_, App>, board: String) -> Result<Steps, CommandError> {
    Ok(app.follow(&board).await?)
}

/// Stops following a company.
#[tauri::command]
pub async fn unfollow(app: State<'_, App>, board: String) -> Result<Steps, CommandError> {
    Ok(app.unfollow(&board).await?)
}

/// Asks the site of a company for its jobs now.
#[tauri::command]
pub async fn check_company(app: State<'_, App>, board: String) -> Result<(), CommandError> {
    Ok(app.check_company(&board).await?)
}

/// Reads a job of a followed company from its site. It saves nothing.
#[tauri::command]
pub async fn read_opening(
    app: State<'_, App>,
    board: String,
    id: String,
) -> Result<LinkedJob, CommandError> {
    Ok(app.read_opening(&board, &id).await?)
}

/// Searches in the open board of remote jobs.
#[tauri::command]
pub async fn search_remote(
    app: State<'_, App>,
    search: RemoteSearch,
) -> Result<RemoteView, CommandError> {
    Ok(app.search_remote(search).await?)
}

/// Opens a public page with the browser of the person.
#[tauri::command]
pub async fn open_page(app: State<'_, App>, address: String) -> Result<(), CommandError> {
    Ok(app.open_page(&address).await?)
}

/// Corrects a job. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change_job(
    app: State<'_, App>,
    id: String,
    changes: Vec<JobChange>,
    writing: Option<String>,
) -> Result<JobView, CommandError> {
    Ok(app.change_job(&id, &changes, writing.as_deref()).await?)
}

/// Writes a new fact as the answer to a requirement of a job.
#[tauri::command]
pub async fn answer(
    app: State<'_, App>,
    id: String,
    answer: NewAnswer,
) -> Result<Moved, CommandError> {
    Ok(app.answer(&id, answer).await?)
}

/// Makes the CV of a job for the screen.
#[tauri::command]
pub async fn cv(app: State<'_, App>, id: String) -> Result<CvView, CommandError> {
    Ok(app.cv_view(&id).await?)
}

/// Reads the CV of a job as a machine does.
#[tauri::command]
pub async fn cv_text(
    app: State<'_, App>,
    id: String,
    kind: FileKind,
) -> Result<CvText, CommandError> {
    Ok(app.cv_text(&id, kind).await?)
}

/// Saves the CV of a job where the person says. `title` is the one of the dialog. Without a place there is no file.
#[tauri::command]
pub async fn save_cv(
    handle: AppHandle,
    app: State<'_, App>,
    id: String,
    kind: FileKind,
    title: String,
) -> Result<Option<SavedCv>, CommandError> {
    let file = app.cv_file(&id, kind).await?;
    save::save(&handle, file, &title).await
}

/// Moves the applications to some jobs.
#[tauri::command]
pub async fn happen(
    app: State<'_, App>,
    ids: Vec<Id>,
    happened: Happened,
) -> Result<Rows, CommandError> {
    Ok(app.happen(&ids, happened).await?)
}

/// Says when the app reminds the person of an application.
#[tauri::command]
pub async fn remind(app: State<'_, App>, id: String, remind: Remind) -> Result<Rows, CommandError> {
    Ok(app.remind(&id, remind).await?)
}

/// Waits until the work in the background finished more applications than the interface knows.
#[tauri::command]
pub async fn progress(app: State<'_, App>, since: usize) -> Result<Progress, CommandError> {
    Ok(app.progress(since).await?)
}

/// Tells an error of the app in a document.
fn report(error: &AppError) {
    eprintln!("The documents: {error}");
}

/// The files of an application, made again when they are old.
#[tauri::command]
pub async fn files(app: State<'_, App>, id: String) -> Result<FilesView, CommandError> {
    Ok(app.files(&id, report).await?)
}

/// Shows the files of an application in their folder.
#[tauri::command]
pub async fn show_files(app: State<'_, App>, id: String) -> Result<FilesView, CommandError> {
    Ok(app.show_files(&id, report).await?)
}

/// Opens the page or the email address where the person applies. The interface never gives an address.
#[tauri::command]
pub async fn open_address(app: State<'_, App>, id: String) -> Result<(), CommandError> {
    Ok(app.open_address(&id).await?)
}

/// Reads which browsers the extension reaches.
#[tauri::command]
pub async fn extension(app: State<'_, App>) -> Result<Option<ExtensionView>, CommandError> {
    Ok(app.extension().await?)
}

/// Writes the extension, and connects the browsers with the app.
#[tauri::command]
pub async fn connect_browsers(app: State<'_, App>) -> Result<Option<ExtensionView>, CommandError> {
    Ok(app.connect_browsers().await?)
}

/// Shows the folder of the extension.
#[tauri::command]
pub async fn show_extension(app: State<'_, App>) -> Result<(), CommandError> {
    Ok(app.show_extension().await?)
}

/// Reads the form of an application.
#[tauri::command]
pub async fn sheet(app: State<'_, App>, id: String) -> Result<SheetView, CommandError> {
    Ok(app.sheet(&id).await?)
}

/// Does the same with some questions of some applications. `writing` names the field where the person writes.
#[tauri::command]
pub async fn reply(
    app: State<'_, App>,
    targets: Vec<Target>,
    reply: Reply,
    writing: Option<String>,
) -> Result<Rows, CommandError> {
    Ok(app.reply(&targets, &reply, writing.as_deref()).await?)
}

/// Says in which country a job is.
#[tauri::command]
pub async fn choose_country(
    app: State<'_, App>,
    id: String,
    country: Option<String>,
) -> Result<SheetView, CommandError> {
    Ok(app.choose_country(&id, country).await?)
}

/// Reads what needs the person now.
#[tauri::command]
pub async fn today(app: State<'_, App>) -> Result<TodayView, CommandError> {
    Ok(app.today().await?)
}

/// Reads the saved answers.
#[tauri::command]
pub async fn library(app: State<'_, App>, language: Language) -> Result<LibraryView, CommandError> {
    Ok(app.library(language).await)
}

/// Changes the saved answers. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change_library(
    app: State<'_, App>,
    change: LibraryChange,
    language: Language,
    writing: Option<String>,
) -> Result<LibraryView, CommandError> {
    Ok(app
        .change_library(change, language, writing.as_deref())
        .await?)
}

/// Reads what was sent to a job, from the copy of that day.
#[tauri::command]
pub async fn sent(app: State<'_, App>, id: String) -> Result<SentView, CommandError> {
    Ok(app.sent(&id).await?)
}

/// Reads the notes and the contacts of an application.
#[tauri::command]
pub async fn journal(app: State<'_, App>, id: String) -> Result<JournalView, CommandError> {
    Ok(app.journal(&id).await?)
}

/// Changes the notes or the contacts of an application. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change_journal(
    app: State<'_, App>,
    id: String,
    change: JournalChange,
    writing: Option<String>,
) -> Result<JournalView, CommandError> {
    Ok(app.change_journal(&id, change, writing.as_deref()).await?)
}

/// Reads the letter of an application, or the one that the app proposes.
#[tauri::command]
pub async fn letter(app: State<'_, App>, id: String) -> Result<LetterView, CommandError> {
    Ok(app.letter(&id).await?)
}

/// Changes the letter of an application. `writing` names the field where the person writes.
#[tauri::command]
pub async fn change_letter(
    app: State<'_, App>,
    id: String,
    change: LetterChange,
    writing: Option<String>,
) -> Result<LetterView, CommandError> {
    Ok(app.change_letter(&id, change, writing.as_deref()).await?)
}

/// Saves the letter of an application where the person says, as `save_cv` does.
#[tauri::command]
pub async fn save_letter(
    handle: AppHandle,
    app: State<'_, App>,
    id: String,
    kind: FileKind,
    title: String,
) -> Result<Option<SavedCv>, CommandError> {
    let file = app.letter_file(&id, kind).await?;
    save::save(&handle, file, &title).await
}

/// Saves a table of all jobs where the person says, as `save_cv` does. It gives the name of the file.
#[tauri::command]
pub async fn save_table(
    handle: AppHandle,
    app: State<'_, App>,
    language: Language,
    title: String,
) -> Result<Option<String>, CommandError> {
    let file = app.table(language).await?;
    save::save_table(&handle, file, &title).await
}

/// The version of the app and the hosts that it can ask.
#[tauri::command]
pub fn about(app: State<'_, App>) -> About {
    app.about()
}

/// Asks where the backup goes and saves it there. Returns the name of the file.
#[tauri::command]
pub async fn save_backup(
    handle: AppHandle,
    app: State<'_, App>,
    title: String,
) -> Result<Option<String>, CommandError> {
    save::save_backup(&handle, &app, &title).await
}

/// Asks for a backup and reads what it has. Nothing changes yet.
#[tauri::command]
pub async fn choose_backup(
    handle: AppHandle,
    app: State<'_, App>,
    title: String,
) -> Result<Option<BackupView>, CommandError> {
    save::choose_backup(&handle, &app, &title).await
}

/// Forgets the chosen backup.
#[tauri::command]
pub async fn leave_backup(app: State<'_, App>) -> Result<(), CommandError> {
    app.leave_backup().await;
    Ok(())
}

/// Puts the chosen backup in the place of everything.
#[tauri::command]
pub async fn restore(app: State<'_, App>) -> Result<(), CommandError> {
    Ok(app.restore().await?)
}

/// Deletes everything, and returns what is still there.
#[tauri::command]
pub async fn delete_everything(app: State<'_, App>) -> Result<Vec<Left>, CommandError> {
    Ok(app.delete_everything().await?)
}

/// Deletes a job.
#[tauri::command]
pub async fn remove_job(app: State<'_, App>, id: String) -> Result<JobsView, CommandError> {
    Ok(app.remove_job(&id).await?)
}

/// Goes back one step.
#[tauri::command]
pub async fn undo(app: State<'_, App>) -> Result<Moved, CommandError> {
    Ok(app.undo().await?)
}

/// Repeats the last step that was undone.
#[tauri::command]
pub async fn redo(app: State<'_, App>) -> Result<Moved, CommandError> {
    Ok(app.redo().await?)
}

/// Shows the window when the first colors and texts are right.
#[tauri::command]
pub fn show_window(handle: AppHandle) -> Result<(), CommandError> {
    Ok(window::show(&handle)?)
}

/// Answers when the person closes the window. The interface then calls [`stay_open`] or [`close_window`].
#[tauri::command]
pub async fn closing(handle: AppHandle) {
    window::closing(&handle).await;
}

/// Keeps the window open. The interface stores what waits, and asks the person about what it cannot store.
#[tauri::command]
pub fn stay_open(handle: AppHandle) {
    window::stay_open(&handle);
}

/// Closes the window. Everything is stored, or the person accepts that it is not.
#[tauri::command]
pub fn close_window(handle: AppHandle) -> Result<(), CommandError> {
    Ok(window::close(&handle)?)
}

/// Writes a request for a model and keeps it until its answer comes. Nothing leaves the device.
#[tauri::command]
pub async fn ask_help(
    app: State<'_, App>,
    ask: HelpAsk,
    language: Language,
) -> Result<Help, CommandError> {
    Ok(app.ask_help(ask, language).await?)
}

/// Reads the answer of a model to a request. Nothing changes.
#[tauri::command]
pub async fn read_help(
    app: State<'_, App>,
    id: String,
    answer: String,
) -> Result<Vec<Proposal>, CommandError> {
    Ok(app.read_help(&id, &answer).await?)
}

/// Looks at the words of a proposal again, after the person edited them.
#[tauri::command]
pub async fn look_help(
    app: State<'_, App>,
    id: String,
    index: usize,
    text: String,
) -> Result<Vec<HelpMark>, CommandError> {
    Ok(app.look_help(&id, index, &text).await?)
}

/// Puts a proposal in its place, unless something in it has no fact.
#[tauri::command]
pub async fn use_help(
    app: State<'_, App>,
    id: String,
    index: usize,
    text: String,
) -> Result<HelpStep, CommandError> {
    Ok(app.use_help(&id, index, &text).await?)
}

/// Writes a new fact that the person says is true, and puts the proposal in its place if nothing else is without one.
#[tauri::command]
pub async fn affirm_help(
    app: State<'_, App>,
    id: String,
    index: usize,
    text: String,
    truth: NewTruth,
) -> Result<HelpStep, CommandError> {
    Ok(app.affirm_help(&id, index, &text, truth).await?)
}

/// Forgets a request.
#[tauri::command]
pub async fn end_help(app: State<'_, App>, id: String) -> Result<(), CommandError> {
    app.end_help(&id).await;
    Ok(())
}

/// Reads the server of a model that the person chose. Nothing leaves the device.
#[tauri::command]
pub async fn server(app: State<'_, App>) -> Result<ServerView, CommandError> {
    Ok(app.server().await?)
}

/// Asks a server for its models, and keeps it when it answers.
#[tauri::command]
pub async fn connect_server(
    app: State<'_, App>,
    server: NewServer,
) -> Result<ServerStep, CommandError> {
    Ok(app.connect_server(server).await?)
}

/// Lists the models of the server.
#[tauri::command]
pub async fn server_models(app: State<'_, App>) -> Result<Vec<ModelView>, CommandError> {
    Ok(app.server_models().await?)
}

/// Chooses one of the models of the server.
#[tauri::command]
pub async fn choose_model(app: State<'_, App>, id: String) -> Result<ServerView, CommandError> {
    Ok(app.choose_model(&id).await?)
}

/// Forgets the server and its key.
#[tauri::command]
pub async fn disconnect_server(app: State<'_, App>) -> Result<ServerStep, CommandError> {
    Ok(app.disconnect_server().await?)
}

/// Sends a request to the server that the person sees, and reads the answer.
#[tauri::command]
pub async fn send_help(
    app: State<'_, App>,
    id: String,
    address: String,
    model: String,
) -> Result<Vec<Proposal>, CommandError> {
    Ok(app.send_help(&id, &address, &model).await?)
}

/// Stops the sending of a request. The request stays.
#[tauri::command]
pub async fn stop_help(app: State<'_, App>, id: String) -> Result<(), CommandError> {
    app.stop_help(&id).await;
    Ok(())
}
