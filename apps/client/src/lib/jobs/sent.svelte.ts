import { steps as shared, Steps } from "$lib/app/steps.svelte";
import type { Backend, SentView } from "$lib/backend";

/** What was sent to the open job. Nobody can change it, so this only reads. */
export class SentStore {
  view = $state.raw<SentView>();
  /** The last read did not come. */
  isUnread = $state(false);
  /** What the system could not open. */
  unopened = $state<"address" | "folder">();
  readonly steps: Steps;
  #backend: Backend | undefined;
  #job: string | undefined;

  constructor(steps = new Steps()) {
    this.steps = steps;
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Reads what was sent to a job. One that was sent again has another copy, so it is read again. */
  async show(job: string): Promise<void> {
    if (this.#job !== job) this.close();
    this.#job = job;
    const isRead = await this.steps.read(async () => {
      const view = await this.#core.sent(job);
      if (this.#job === job) this.view = view;
      return undefined;
    });
    if (this.#job === job) this.isUnread = !isRead;
  }

  /** The person left the job, or took back that it was sent. */
  close(): void {
    this.#job = undefined;
    this.view = undefined;
    this.isUnread = false;
    this.unopened = undefined;
  }

  /** Shows the files that were sent in their own folder. */
  async showFiles(): Promise<void> {
    await this.#open("folder", (job) => this.#core.showFiles(job));
  }

  /** Opens the address where the person applied. */
  async openAddress(): Promise<void> {
    await this.#open("address", (job) => this.#core.openAddress(job));
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  async #open(what: "address" | "folder", work: (job: string) => Promise<unknown>): Promise<void> {
    const job = this.#job;
    if (job === undefined) return;
    this.unopened = undefined;
    await this.steps.rest();
    try {
      await work(job);
    } catch (error) {
      console.error(error);
      if (this.#job === job) this.unopened = what;
    }
  }
}

export const sent = new SentStore(shared);
