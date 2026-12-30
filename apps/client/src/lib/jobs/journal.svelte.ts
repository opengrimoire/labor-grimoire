import { steps as shared, Steps } from "$lib/app/steps.svelte";
import type { Backend, JournalChange, JournalView } from "$lib/backend";

/** The notes and the contacts of the open job. The core owns them, and this has its last answer. */
export class JournalStore {
  view = $state.raw<JournalView>();
  /** The last read did not come. */
  isUnread = $state(false);
  readonly steps: Steps;
  #backend: Backend | undefined;
  #job: string | undefined;

  constructor(steps = new Steps()) {
    this.steps = steps;
    // The fields show the text of the core again after an undo, so the notes have to be here before that.
    steps.follow(async ({ applications }) => {
      const open = this.#job;
      if (open === undefined || !this.view || !applications.includes(open)) return;
      try {
        await this.#read(open);
      } catch (error) {
        // The step itself happened.
        console.error(error);
        this.isUnread = true;
      }
    });
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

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

  /** Changes the notes or the contacts of a job, as in {@link Steps.change}. */
  change(job: string, change: JournalChange, writing?: string): Promise<boolean> {
    return this.steps.change(
      async () => this.#show(job, await this.#core.changeJournal(job, change, writing)),
      writing,
    );
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  async #read(job: string): Promise<JournalView> {
    return this.#show(job, await this.#core.journal(job));
  }

  #show(job: string, view: JournalView): JournalView {
    if (this.#job === job) this.view = view;
    return view;
  }
}

export const journal = new JournalStore(shared);
