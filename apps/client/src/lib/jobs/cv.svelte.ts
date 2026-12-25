import type { Backend, CvView, Design, JobView, ProfileView } from "$lib/backend";

/** Everything that decides how a CV looks. */
export interface CvSource {
  readonly job: JobView;
  readonly profile: ProfileView | undefined;
  readonly design: Design;
}

/** The CV of the open job. Each change makes a new one, and only the newest answer is drawn. */
export class CvStore {
  view = $state.raw<CvView>();
  /** The last CV could not be made. The one before it stays on the screen. */
  hasFailed = $state(false);
  #backend: Backend | undefined;
  #source: CvSource | undefined;
  #making: Promise<void> | undefined;
  /** Something changed after the core started to make the last CV. */
  #isOld = false;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Makes the CV of a job, after something that it depends on changed. */
  async show(source: CvSource): Promise<void> {
    if (this.#source?.job.id !== source.job.id) {
      this.view = undefined;
      this.hasFailed = false;
    }
    this.#source = source;
    await this.again();
  }

  /** Makes the same CV again, for example after a failure. */
  again(): Promise<void> {
    this.#isOld = true;
    // One at a time: while the person writes, the letters between two answers need no page of their own.
    this.#making ??= this.#make();
    return this.#making;
  }

  /** The CV of a job with every change until now, or nothing when another job is open. */
  async settled(job: string): Promise<CvView | undefined> {
    await this.#making;
    return this.#source?.job.id === job ? this.view : undefined;
  }

  async #make(): Promise<void> {
    while (this.#isOld) {
      this.#isOld = false;
      await this.#ask();
    }
    this.#making = undefined;
  }

  async #ask(): Promise<void> {
    const job = this.#source?.job.id;
    if (job === undefined) return;
    try {
      if (!this.#backend) throw new Error("the core is not there yet");
      const view = await this.#backend.cv(job);
      if (this.#source?.job.id !== job) return;
      this.view = view;
      this.hasFailed = false;
    } catch (error) {
      console.error(error);
      if (this.#source?.job.id === job) this.hasFailed = true;
    }
  }
}

export const cv = new CvStore();
