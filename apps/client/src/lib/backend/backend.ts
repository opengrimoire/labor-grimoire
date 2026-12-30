import type { CvText, CvView, FileKind, NewAnswer, SavedCv } from "./cv";
import type {
  AddedJob,
  FoundJob,
  LinkedJob,
  Happened,
  JobChange,
  JobsView,
  JobView,
  Moved,
  Progress,
  Remind,
  Rows,
  StepsView,
} from "./job";
import type { ExtensionView } from "./extension";
import type { FilesView } from "./files";
import type { CompanyOffer, FindView, JobFilter, LocalCompanies, RemoteSearch, RemoteView } from "./find";
import type { LibraryChange, LibraryView, Reply, SheetView, Target, TodayView } from "./forms";
import type { Help, HelpAsk, HelpMark, HelpStep, NewTruth, HelpProposal } from "./help";
import type { ModelView, NewServer, ServerStep, ServerView } from "./server";
import type { JournalChange, JournalView } from "./journal";
import type { LetterChange, LetterView } from "./letter";
import type { Change, Language, ProfileView, Received } from "./profile";
import type { SentView } from "./sent";
import type { About, BackupView, Left } from "./settings";
import type { Preferences, Setting } from "./types";
import type { WindowFrame } from "./window";

/** What the interface can ask of the core. The desktop app and the page in a browser both offer it. */
export interface Backend {
  /** Reads the choices of the user. */
  preferences(): Promise<Preferences>;
  /** Stores one choice of the user. */
  saveSetting(setting: Setting): Promise<void>;
  /** Reads the profile. */
  profile(): Promise<ProfileView>;
  /**
   * Changes the profile. All changes happen or none, and they are one step of undo.
   *
   * @param writing - Name of the field where the person writes. Changes with the same name, one after the other, are
   * one step together.
   */
  change(changes: readonly Change[], writing?: string): Promise<ProfileView>;
  /** Goes back one step, of the profile or of a job. */
  undo(): Promise<Moved>;
  /** Repeats the last step that was undone. */
  redo(): Promise<Moved>;
  /**
   * Puts what is new in a file, or in a pasted text, into the profile as drafts. It is one step of undo.
   *
   * @param name - Name of the file, or an empty text.
   * @param data - The bytes as Base64.
   */
  receive(name: string, data: string): Promise<Received>;
  /** Reads the list of the jobs. */
  jobs(): Promise<JobsView>;
  /** Reads one job. */
  job(id: string): Promise<JobView>;
  /** Saves the text of a posting. The same text again gives the job that has it. */
  addJob(text: string): Promise<AddedJob>;
  /** Asks the site of a link for its job. It saves nothing, and it can take half a minute. */
  readLink(text: string): Promise<LinkedJob>;
  /** Saves the job of a page. A job that is there already stays as it is. */
  addFound(found: FoundJob): Promise<AddedJob>;
  /** Reads the jobs of the companies that the person follows. The person sees them now, so they are not new tomorrow. */
  find(filter: JobFilter): Promise<FindView>;
  /**
   * Finds companies by their name or by a link of their jobs. Those with jobs in the country come first. It asks no
   * site.
   */
  searchCompanies(text: string, country: string | null): Promise<readonly CompanyOffer[]>;
  /** The first companies, by name, that had open jobs in a country. It asks no site. */
  localCompanies(country: string, most: number): Promise<LocalCompanies>;
  /** Starts to follow a company. Its jobs come with {@link Backend.checkCompany}. It is one step of undo. */
  follow(board: string): Promise<StepsView>;
  /** Stops following a company. It is one step of undo. */
  unfollow(board: string): Promise<StepsView>;
  /** Asks the site of a company for its jobs. What went wrong there is in the company. It can take half a minute. */
  checkCompany(board: string): Promise<void>;
  /** Asks the site of a followed company for one job, as {@link Backend.readLink}. */
  readOpening(board: string, id: string): Promise<LinkedJob>;
  /**
   * Searches remote jobs in the open board. It asks the site, so only call it when the person searches.
   * {@link Backend.readLink} reads one of them to save it.
   */
  searchRemote(search: RemoteSearch): Promise<RemoteView>;
  /** Opens a public page with the browser of the person. */
  openPage(address: string): Promise<void>;
  /**
   * Corrects a job. All changes happen or none, and they are one step of undo.
   *
   * @param writing - Name of the field where the person writes, as in `change`.
   */
  changeJob(id: string, changes: readonly JobChange[], writing?: string): Promise<JobView>;
  /** Writes a new fact as the answer to a requirement. The fact stays in the CV of this job, and it is one step of undo. */
  answer(id: string, answer: NewAnswer): Promise<Moved>;
  /** Makes the CV of a job. */
  cv(id: string): Promise<CvView>;
  /** Reads the CV of a job as a machine does. */
  cvText(id: string, kind: FileKind): Promise<CvText>;
  /**
   * Saves the CV of a job where the person says. The page never knows the folder.
   *
   * @param title - The title of the dialog that asks for the place.
   * @returns Nothing when the person closes the dialog without a place.
   */
  saveCv(id: string, kind: FileKind, title: string): Promise<SavedCv | null>;
  /**
   * Moves the applications to some jobs. One where this is not possible stays as it is. It is one step of undo for all
   * of them.
   */
  happen(ids: readonly string[], happened: Happened): Promise<Rows>;

  /** Says when the app reminds the person of an application that was sent. */
  remind(id: string, remind: Remind): Promise<Rows>;
  /**
   * Waits until the work in the background finished more applications.
   *
   * @param since - The number in the last answer, or 0.
   */
  progress(since: number): Promise<Progress>;
  /** Gives the files of an application, and makes them again when they are old. */
  files(id: string): Promise<FilesView>;
  /** Shows the files of an application in their folder. */
  showFiles(id: string): Promise<FilesView>;
  /** Opens the address where the person applies, with the program of the system. */
  openAddress(id: string): Promise<void>;
  /** Reads which browsers the extension reaches. There is nothing when the app keeps nothing. */
  extension(): Promise<ExtensionView | null>;
  /** Writes the folder of the extension, and connects the browsers with the app. */
  connectBrowsers(): Promise<ExtensionView | null>;
  /** Shows the folder of the extension in the program of the system. */
  showExtension(): Promise<void>;
  /** Reads the form of an application. */
  sheet(id: string): Promise<SheetView>;
  /**
   * Does the same with some questions of some applications. It is one step of undo.
   *
   * @param writing - Name of the field where the person writes, as in `change`.
   */
  reply(targets: readonly Target[], reply: Reply, writing?: string): Promise<Rows>;
  /** Says in which country a job is. With `null` the posting says it. */
  chooseCountry(id: string, country: string | null): Promise<SheetView>;
  /** Reads what needs the person now, over all applications. */
  today(): Promise<TodayView>;
  /** Reads the saved answers, with their texts in a language. */
  library(language: Language): Promise<LibraryView>;
  /**
   * Changes the saved answers. It is one step of undo.
   *
   * @param writing - Name of the field where the person writes, as in `change`.
   */
  changeLibrary(change: LibraryChange, language: Language, writing?: string): Promise<LibraryView>;
  /** Reads what was sent to a job, from the copy of that day. */
  sent(id: string): Promise<SentView>;
  /** Reads the notes and the contacts of an application. */
  journal(id: string): Promise<JournalView>;
  /** Changes the notes or the contacts. It is one step of undo. `writing` is as in `changeLetter`. */
  changeJournal(id: string, change: JournalChange, writing?: string): Promise<JournalView>;
  /** Reads the letter of an application, or the one that the app proposes. */
  letter(id: string): Promise<LetterView>;
  /**
   * Changes the letter of an application. It is one step of undo.
   *
   * @param writing - Name of the field where the person writes, as in `change`.
   */
  changeLetter(id: string, change: LetterChange, writing?: string): Promise<LetterView>;
  /** Saves the letter of an application, as `saveCv` does. It fails when the letter is not ready. */
  saveLetter(id: string, kind: FileKind, title: string): Promise<SavedCv | null>;
  /** Writes a request for a model, with all that would leave the device. Nothing leaves it. */
  askHelp(ask: HelpAsk, language: Language): Promise<Help>;
  /** Reads what a model answered to a request. Nothing changes. */
  readHelp(id: string, answer: string): Promise<readonly HelpProposal[]>;
  /** Finds what no fact supports in the words of a proposal, after the person edited them. */
  lookHelp(id: string, index: number, text: string): Promise<readonly HelpMark[]>;
  /** Puts a proposal in its place, unless a part of it has no fact. It is one step of undo. */
  useHelp(id: string, index: number, text: string): Promise<HelpStep>;
  /** Writes a fact that the person says is true, and uses the proposal when nothing else is without one. */
  affirmHelp(id: string, index: number, text: string, truth: NewTruth): Promise<HelpStep>;
  /** Forgets a request. */
  endHelp(id: string): Promise<void>;
  /** Reads the server of a model that the person chose. Nothing leaves the device. */
  server(): Promise<ServerView>;
  /** Asks a server for its models, and keeps it when it answers. This does not prove that the key works. */
  connectServer(server: NewServer): Promise<ServerStep>;
  /** Lists the models of the server. */
  serverModels(): Promise<readonly ModelView[]>;
  chooseModel(id: string): Promise<ServerView>;
  /** Forgets the server and its key. */
  disconnectServer(): Promise<ServerStep>;
  /**
   * Sends a request to the server, and reads the answer. It can take minutes.
   *
   * @param address - The server that the person sees. The core sends nothing to another one.
   * @param model - The model that the person sees, by its id. The core asks no other one.
   */
  sendHelp(id: string, address: string, model: string): Promise<readonly HelpProposal[]>;
  /** Stops the sending of a request. The request stays. */
  stopHelp(id: string): Promise<void>;
  /** Saves a table of all jobs for a spreadsheet, as `saveCv` does. It gives the name of the file. */
  saveTable(language: Language, title: string): Promise<string | null>;
  /** The version of the app and the hosts that it can ask. It asks none of them for this. */
  about(): Promise<About>;
  /** Saves everything in one file, as `saveTable` does. It gives the name of the file. */
  saveBackup(title: string): Promise<string | null>;
  /** Lets the person choose a backup, and reads what it has. Nothing changes yet. Null means that the dialog was closed. */
  chooseBackup(title: string): Promise<BackupView | null>;
  /** Forgets the chosen backup. */
  leaveBackup(): Promise<void>;
  /** Puts the chosen backup in the place of everything. The page must load again after it. */
  restore(): Promise<void>;
  /** Deletes everything, and gives what is still there. The page must load again after it. */
  deleteEverything(): Promise<readonly Left[]>;
  /** Deletes a job. Undo brings it back until the app closes. */
  removeJob(id: string): Promise<JobsView>;
  readonly window: WindowFrame;
  /** Shows the window, which starts hidden. */
  showWindow(): Promise<void>;
  /** Ends when the person closes the window. The window closes by itself soon after, except after `stayOpen`. */
  closing(): Promise<void>;
  /** The window stays open until `closeWindow`, or until the person closes it again. */
  stayOpen(): Promise<void>;
  /** Closes the window. */
  closeWindow(): Promise<void>;
}

/** Sends a command to a core, and gives its answer or throws its error. */
export type Send = (command: string, input: Readonly<Record<string, unknown>>) => Promise<unknown>;
