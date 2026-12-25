import { steps as shared, Steps } from "$lib/app/steps.svelte";
import type { Backend, JobRow, LetterChange, LetterView } from "$lib/backend";
import { jobs } from "./store.svelte";

/** The letter of the open job. The core owns it, and this has its last answer. */
export class LetterStore {
  view = $state.raw<LetterView>();
  /** The last read did not come. */
  isUnread = $state(false);
  readonly steps: Steps;
  #backend: Backend | undefined;
  #job: string | undefined;
  readonly #onrow: (row: JobRow) => void;

  /** @param onrow - Gets the job of each answer, because a letter can be what an application waits for. */
  constructor(steps = new Steps(), onrow: (row: JobRow) => void = () => undefined) {
    this.steps = steps;
    this.#onrow = onrow;
    // The fields show the text of the core again after an undo, so the letter has to be here before that.
    steps.follow(async ({ job, library, applications }) => {
      const open = this.#job;
      if (open === undefined || !this.view) return;
      if (!library && job !== open && !applications.includes(open)) return;
      try {
        await this.#read(open);
      } catch (error) {
        // The step itself happened. A job that went away has no letter, and its page closes.
        console.error(error);
        this.isUnread = true;
      }
    });
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Reads the letter of a job, also after something that it depends on changed. */
  async show(job: string): Promise<void> {
    if (this.#job !== job) this.view = undefined;
    this.#job = job;
    const isRead = await this.steps.read(() => this.#read(job));
    if (this.#job === job) this.isUnread = !isRead;
  }

  /** The person left the job. */
  close(): void {
    this.#job = undefined;
    this.view = undefined;
    this.isUnread = false;
  }

  /** Changes the letter of a job, as in {@link Steps.change}. */
  change(job: string, change: LetterChange, writing?: string): Promise<boolean> {
    return this.steps.change(
      async () => this.#show(job, await this.#core.changeLetter(job, change, writing)),
      writing,
    );
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  async #read(job: string): Promise<LetterView> {
    return this.#show(job, await this.#core.letter(job));
  }

  #show(job: string, view: LetterView): LetterView {
    if (this.#job === job) this.view = view;
    this.#onrow(view.row);
    return view;
  }
}

export const letter = new LetterStore(shared, (row) => {
  jobs.update(row);
});
