import { steps as shared, Steps } from "$lib/app/steps.svelte";
import {
  CoreError,
  type Backend,
  type JobChange,
  type JobRow,
  type JobView,
  type Moved,
  type NewAnswer,
  type PostingProblem,
} from "$lib/backend";

/** What happened to a pasted text. `known` is a job that was there already. */
export type Added = "new" | "known" | PostingProblem | "not_saved";

function rowOf({ id, added, opening, about, state, failed, sent, closed }: JobView): JobRow {
  return { id, added, opening, about, state, failed, sent, closed };
}

/** The saved jobs on the screen. The core owns them, and this has its last answers. */
export class JobStore {
  /** The last saved job is first. Nothing while the list is not read. */
  rows = $state.raw<readonly JobRow[]>();
  /** The job on the screen, or nothing while it is not read. */
  job = $state.raw<JobView>();
  /** Name of the job that the person opened. Without one, the page is the list. */
  opened = $state<string>();
  /** The last thing to read did not come. */
  isUnread = $state(false);
  readonly steps: Steps;
  #backend: Backend | undefined;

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
      const list = await this.#core.jobs();
      this.rows = list.jobs;
      return this.opened === undefined ? list : this.#read(this.opened);
    }));
  }

  /** Opens a job. The page shows it when it is there. */
  async open(id: string): Promise<void> {
    if (this.job?.id !== id) this.job = undefined;
    this.opened = id;
    this.isUnread = false;
    const isRead = await this.steps.read(() => this.#read(id));
    if (this.opened === id) this.isUnread = !isRead;
  }

  /** Goes back to the list. */
  close(): void {
    this.opened = undefined;
    this.isUnread = false;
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

  /** Shows in the list what an answer about something else says of a job. */
  update(row: JobRow): void {
    this.rows = this.rows?.map((one) => (one.id === row.id ? row : one));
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

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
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
      this.rows = (await this.#core.jobs()).jobs;
      const isThere = this.rows.some(({ id }) => id === job);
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
