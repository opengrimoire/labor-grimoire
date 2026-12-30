import { copy } from "$lib/app/copy";
import { steps as shared, Steps } from "$lib/app/steps.svelte";
import type { Backend, FilesView, JobRow, Reply, SheetView } from "$lib/backend";
import { jobs } from "./store.svelte";

/** The last answer that the person copied. */
interface Copied {
  readonly key: string;
  readonly text: string;
  /** The text is on the clipboard. */
  readonly isThere: boolean;
}

/** The questions of the form of the open job, and its files. The core owns them, and this has its last answers. */
export class FormStore {
  view = $state.raw<SheetView>();
  /** The files that are ready, or nothing while the app did not say it. */
  files = $state.raw<FilesView>();
  /** The last read of the questions did not come. */
  isUnread = $state(false);
  /** What the system could not open. */
  unopened = $state<"address" | "folder">();
  copied = $state.raw<Copied>();
  readonly steps: Steps;
  #backend: Backend | undefined;
  #job: string | undefined;
  readonly #onrow: (row: JobRow) => void;

  /** @param onrow - Gets the job of each answer, because a question can be what an application waits for. */
  constructor(steps = new Steps(), onrow: (row: JobRow) => void = () => undefined) {
    this.steps = steps;
    this.#onrow = onrow;
    // The profile, a letter and an answer of another job can all answer a question of this one.
    steps.follow(async () => {
      if (this.#job === undefined || !this.view) return;
      try {
        await this.#read(this.#job);
      } catch (error) {
        // The step itself happened. A job that went away has no form, and its page closes.
        console.error(error);
        this.isUnread = true;
      }
    });
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Reads the questions of a job, also after something that they depend on changed. */
  async show(job: string): Promise<void> {
    if (this.#job !== job) {
      this.close();
      this.#job = job;
    }
    const isRead = await this.steps.read(() => this.#read(job));
    if (this.#job === job) this.isUnread = !isRead;
  }

  /** The person left the job. */
  close(): void {
    this.#job = undefined;
    this.view = undefined;
    this.files = undefined;
    this.isUnread = false;
    this.unopened = undefined;
    this.copied = undefined;
  }

  /** Answers a question of a job. */
  reply(job: string, key: string, reply: Reply): Promise<boolean> {
    return this.steps.change(async () => {
      const rows = await this.#core.reply([{ job, key }], reply);
      rows.jobs.forEach(this.#onrow);
      await this.#read(job);
      return rows;
    }, `answer ${job} ${key}`);
  }

  /** Says in which country a job is, or that nobody knows it. */
  chooseCountry(job: string, country: string | null): Promise<boolean> {
    return this.steps.change(async () => this.#show(job, await this.#core.chooseCountry(job, country)));
  }

  /** Reads the files of the open job. It waits for no change, because the app can have to make them. */
  async readFiles(): Promise<void> {
    await this.#ask((job) => this.#core.files(job));
  }

  /** Shows the files in their folder, as the CV and the letter are now. */
  async showFiles(): Promise<void> {
    this.unopened = undefined;
    await this.steps.rest();
    if (!(await this.#ask((job) => this.#core.showFiles(job)))) this.unopened = "folder";
  }

  /** Opens the address where the person applies. */
  async openAddress(): Promise<void> {
    const job = this.#job;
    if (job === undefined) return;
    this.unopened = undefined;
    await this.steps.rest();
    try {
      await this.#core.openAddress(job);
    } catch (error) {
      console.error(error);
      if (this.#job === job) this.unopened = "address";
    }
  }

  async copy(key: string, text: string): Promise<void> {
    this.copied = { key, text, isThere: await copy(text) };
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  /** Asks for the files of the open job. Gives whether the core could do it. */
  async #ask(work: (job: string) => Promise<FilesView>): Promise<boolean> {
    const job = this.#job;
    if (job === undefined) return true;
    try {
      const files = await work(job);
      if (this.#job === job) this.files = files;
      this.#onrow(files);
      return true;
    } catch (error) {
      console.error(error);
      return false;
    }
  }

  async #read(job: string): Promise<SheetView> {
    return this.#show(job, await this.#core.sheet(job));
  }

  #show(job: string, view: SheetView): SheetView {
    if (this.#job === job) this.view = view;
    this.#onrow(view.row);
    return view;
  }
}

export const form = new FormStore(shared, (row) => {
  jobs.update(row);
});
