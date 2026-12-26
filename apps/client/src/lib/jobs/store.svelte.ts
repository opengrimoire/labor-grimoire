import { steps as shared, Steps } from "$lib/app/steps.svelte";
import {
  CoreError,
  type Backend,
  type FoundJob,
  type Happened,
  type JobChange,
  type JobRow,
  type JobView,
  type JobsView,
  type Language,
  type Moved,
  type NewAnswer,
  type PostingProblem,
  type Remind,
} from "$lib/backend";
import { nameOf } from "./names";

/** What happened to a pasted text. `known` is a job that was there already. */
export type Added = "new" | "known" | PostingProblem | "not_saved";

/** What happened to the job of a page. `isNew` is false for a job that was there already. */
export type AddedFound =
  { readonly id: string; readonly name: string; readonly isNew: boolean } | "unreadable" | "not_saved";

/** What happened to a new address. `refused` is a text that is not one. */
export type AddressResult = "saved" | "refused" | "not_saved";

/** What can stand beside a job. */
export type PaperName = "cv" | "letter" | "form" | "notes";

/** How a job opens. */
export interface Opening {
  readonly paper?: PaperName;
  /** The applications of a review, with this job among them. */
  readonly among?: readonly string[];
}

/** To the application after the open one, or before it. */
export type Way = 1 | -1;

/** Milliseconds until the next question about the work in the background, after one without an answer. */
const PAUSE = 5_000;

/** The parts of a row in one order. */
function rowOf({ id, added, opening, about, state, can, failed, sent, next, closed }: JobRow): JobRow {
  return { id, added, opening, about, state, can, failed, sent, next, closed };
}

function isSameRow(one: JobRow, other: JobRow): boolean {
  return JSON.stringify(rowOf(one)) === JSON.stringify(rowOf(other));
}

/** The saved jobs on the screen. The core owns them, and this has its last answers. */
export class JobStore {
  /** The last saved job is first. Nothing while the list is not read. */
  rows = $state.raw<readonly JobRow[]>();
  /** The job on the screen, or nothing while it is not read. */
  job = $state.raw<JobView>();
  /** Name of the job that the person opened. Without one, the page is the list. */
  opened = $state<string>();
  /** What stands beside the open job first, when what the person pressed was about it. */
  paper = $state.raw<PaperName>();
  /** The applications that the person reviews one after another. It stays the same while they are sent. */
  among = $state.raw<readonly string[]>([]);
  /** The last thing to read did not come. */
  isUnread = $state(false);
  /** How many times something changed without this interface. */
  reports = $state(0);
  /** How many of those times it was the extension of the browser. */
  visits = $state(0);
  /** How many times the open jobs of a followed company were read. */
  companies = $state(0);
  readonly steps: Steps;
  #backend: Backend | undefined;
  readonly #byId = $derived.by(() => Object.fromEntries((this.rows ?? []).map((row) => [row.id, row])));

  constructor(steps = new Steps()) {
    this.steps = steps;
    steps.follow((moved) => this.#follow(moved));
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Reads the list, and the job that is open. */
  async load(): Promise<void> {
    this.isUnread = !(await this.steps.read(async () => {
      const list = await this.#list();
      return this.opened === undefined ? list : this.#read(this.opened);
    }));
  }

  /** Opens a job. The page shows it when it is there. */
  async open(id: string, { paper, among = [] }: Opening = {}): Promise<void> {
    if (this.job?.id !== id) this.job = undefined;
    this.opened = id;
    this.paper = paper;
    this.among = among;
    this.isUnread = false;
    const isRead = await this.steps.read(() => this.#read(id));
    if (this.opened === id) this.isUnread = !isRead;
  }

  /** Goes back to the list. */
  close(): void {
    this.opened = undefined;
    this.paper = undefined;
    this.among = [];
    this.isUnread = false;
  }

  /** A job of the list. */
  row(id: string): JobRow | undefined {
    return this.#byId[id];
  }

  /** The application after or before the open one in the review, or nothing at its ends and outside of a review. */
  neighbor(way: Way): string | undefined {
    const at = this.opened === undefined ? -1 : this.among.indexOf(this.opened);
    return at < 0 ? undefined : this.among[at + way];
  }

  /** Goes on with the review. */
  async go(way: Way): Promise<void> {
    const id = this.neighbor(way);
    if (id !== undefined) await this.open(id, { among: this.among });
  }

  /** Saves the text of a posting. A text that is saved already opens its job. */
  async add(text: string): Promise<Added> {
    let added: Added = "not_saved";
    await this.steps.change(async () => {
      try {
        const { view, is_new } = await this.#core.addJob(text);
        if (is_new) this.rows = [rowOf(view), ...(this.rows ?? [])];
        else this.#open(view);
        added = is_new ? "new" : "known";
        return view;
      } catch (error) {
        if (!(error instanceof CoreError) || error.problem.kind !== "posting") throw error;
        added = error.problem.detail;
        return undefined;
      }
    });
    return added;
  }

  /** Saves the job of a page. The person does other things by now, so a job that is there already does not open. */
  async addFound(found: FoundJob): Promise<AddedFound> {
    let added: AddedFound = "not_saved";
    await this.steps.change(async () => {
      try {
        const { view, is_new } = await this.#core.addFound(found);
        if (is_new) this.rows = [rowOf(view), ...(this.rows ?? [])];
        added = { id: view.id, name: nameOf(view), isNew: is_new };
        return view;
      } catch (error) {
        // The page gave a text that is no posting, for example a far too long one.
        if (!(error instanceof CoreError) || error.problem.kind !== "posting") throw error;
        added = "unreadable";
        return undefined;
      }
    });
    return added;
  }

  /** Corrects a job, as in {@link Steps.change}. */
  change(id: string, changes: readonly JobChange[], writing?: string): Promise<boolean> {
    return this.steps.change(
      async () => this.#show(await this.#core.changeJob(id, changes, writing)),
      writing,
    );
  }

  /** Writes a new fact in the profile, as the answer to a requirement of a job. */
  answer(id: string, answer: NewAnswer): Promise<boolean> {
    return this.steps.change(async () => {
      const moved = await this.#core.answer(id, answer);
      await this.steps.tell(moved);
      return moved.view;
    });
  }

  /** Says what happened to the applications of some jobs. */
  happen(ids: readonly string[], happened: Happened): Promise<boolean> {
    return this.steps.change(async () => {
      const rows = await this.#core.happen(ids, happened);
      for (const row of rows.jobs) this.update(row);
      return rows;
    });
  }

  /** Says when the app reminds the person of an application. */
  remind(id: string, remind: Remind): Promise<boolean> {
    return this.steps.change(async () => {
      const rows = await this.#core.remind(id, remind);
      rows.jobs.forEach((row) => {
        this.update(row);
      });
      return rows;
    });
  }

  /** Says where the person applies. An empty text takes the address away. */
  async writeAddress(id: string, text: string): Promise<AddressResult> {
    let result: AddressResult = "not_saved";
    await this.steps.change(async () => {
      try {
        const view = this.#show(await this.#core.changeJob(id, [{ change: "write_address", text }]));
        result = "saved";
        return view;
      } catch (error) {
        if (!(error instanceof CoreError) || error.problem.kind !== "refused") throw error;
        result = "refused";
        return undefined;
      }
    });
    return result;
  }

  /** Shows what an answer about something else says of a job. */
  update(row: JobRow): void {
    this.rows = this.rows?.map((one) => (one.id === row.id ? row : one));
    // The same row again is no change, so what depends on the job does not start again.
    if (this.job?.id === row.id && !isSameRow(this.job, row)) this.job = { ...this.job, ...rowOf(row) };
  }

  /** Shows each application that the app finishes in the background. It ends only with the page. */
  async watch(pause = PAUSE): Promise<never> {
    for (let since = 0; ;) {
      try {
        const { number, jobs, from_browser, companies } = await this.#core.progress(since);
        since = number;
        this.reports += 1;
        for (const row of jobs) this.update(row);
        if (companies) this.companies += 1;
        if (from_browser) {
          this.visits += 1;
          // A job can be new, and undo has something else to take back.
          if (this.rows) void this.steps.read(() => this.#list());
        }
      } catch (error) {
        console.error(error);
        await new Promise((resolve) => setTimeout(resolve, pause));
      }
    }
  }

  /** Deletes a job. Undo brings it back. */
  remove(id: string): Promise<boolean> {
    return this.steps.change(async () => {
      const list = await this.#core.removeJob(id);
      this.rows = list.jobs;
      if (this.opened === id) this.close();
      return list;
    });
  }

  /**
   * Saves a table of all jobs where the person says, with every change until now.
   *
   * @param title - The title of the dialog.
   * @returns The name of the file, or nothing when the person closed the dialog.
   */
  async saveTable(language: Language, title: string): Promise<string | null> {
    await this.steps.rest();
    return this.#core.saveTable(language, title);
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  /** Reads the list. One that the work in the background made old while it came is read again. */
  async #list(): Promise<JobsView> {
    for (;;) {
      const reports = this.reports;
      const list = await this.#core.jobs();
      if (reports !== this.reports) continue;
      this.rows = list.jobs;
      return list;
    }
  }

  async #read(id: string): Promise<JobView> {
    return this.#show(await this.#core.job(id));
  }

  /** Puts a job on the screen, if the person did not leave it meanwhile, and in the list. */
  #show(view: JobView): JobView {
    if (this.opened === view.id) this.job = view;
    this.update(rowOf(view));
    return view;
  }

  #open(view: JobView): void {
    this.opened = view.id;
    this.paper = undefined;
    // An undo can lead to another application of the same review, or out of it.
    if (!this.among.includes(view.id)) this.among = [];
    this.isUnread = false;
    this.#show(view);
  }

  /**
   * Shows what an undo or a redo changed. A job that came back or went away is something of the list, and a correction
   * is something of the job. A step of applications can be one of many jobs, so it opens no page.
   */
  async #follow({ job, applications }: Moved): Promise<void> {
    if (job === null && applications.length === 0) return;
    const wasThere = this.rows?.some(({ id }) => id === job) ?? false;
    try {
      const list = await this.#list();
      const isThere = list.jobs.some(({ id }) => id === job);
      if (job === null) {
        if (this.opened !== undefined && applications.includes(this.opened)) await this.#read(this.opened);
      } else if (wasThere && isThere) this.#open(await this.#core.job(job));
      else this.close();
    } catch (error) {
      // The step itself happened, so the page only says that it cannot show it.
      console.error(error);
      this.isUnread = true;
    }
  }
}

export const jobs = new JobStore(shared);
