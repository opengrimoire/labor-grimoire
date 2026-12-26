import { CoreError, type Backend, type LinkedJob, type LinkProblem } from "$lib/backend";
import { JobStore, jobs as shared } from "$lib/jobs/store.svelte";

/** Why a job of a list could not be saved. */
export type SaveProblem = { readonly why: "not_saved" } | LinkProblem;

/** What happens to one job of a list, after the person wants it. */
export type Saving =
  | { readonly is: "saving" }
  /** It stays the saved job of this row, also when undo takes it away and brings it back. */
  | { readonly is: "saved"; readonly id: string }
  | { readonly is: "refused"; readonly problem: SaveProblem };

/** Saves jobs of the lists of "Find". Each one is read from its site first, and the person can go on meanwhile. */
export class SavingStore {
  /** By the name of the row in its list. Two jobs can have the same page. */
  #all = $state.raw<Readonly<Record<string, Saving>>>({});
  readonly #jobs: JobStore;

  constructor(jobs: JobStore) {
    this.#jobs = jobs;
  }

  of(row: string): Saving | undefined {
    return this.#all[row];
  }

  /**
   * The saved job of a row, while it exists.
   *
   * @param known - The job that the core knew when it gave the row.
   */
  jobOf(row: string, known: string | null): string | undefined {
    const saving = this.of(row);
    const id = saving?.is === "saved" ? saving.id : known;
    return id !== null && this.#jobs.row(id) ? id : undefined;
  }

  /** Whether a job was saved from here. */
  has(id: string): boolean {
    return Object.values(this.#all).some((saving) => saving.is === "saved" && saving.id === id);
  }

  /** Reads a job from its site and saves it. */
  async save(row: string, read: () => Promise<LinkedJob>): Promise<void> {
    if (this.of(row)?.is === "saving") return;
    this.#set(row, { is: "saving" });
    this.#set(row, await this.#save(read));
  }

  async #save(read: () => Promise<LinkedJob>): Promise<Saving> {
    try {
      const linked = await read();
      if (linked.kind === "known") return { is: "saved", id: linked.id };
      const added = await this.#jobs.addFound(linked.job);
      if (typeof added === "string") return { is: "refused", problem: { why: added } };
      return { is: "saved", id: added.id };
    } catch (error) {
      if (error instanceof CoreError && error.problem.kind === "link") {
        return { is: "refused", problem: error.problem.detail };
      }
      console.error(error);
      return { is: "refused", problem: { why: "not_saved" } };
    }
  }

  #set(row: string, saving: Saving): void {
    this.#all = { ...this.#all, [row]: saving };
  }
}

export const saving = new SavingStore(shared);

/** Opens pages in the browser of the person. */
export class PageOpener {
  hasFailed = $state(false);
  #backend: Backend | undefined;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  async open(address: string): Promise<void> {
    try {
      if (!this.#backend) throw new Error("the core is not there yet");
      await this.#backend.openPage(address);
      this.hasFailed = false;
    } catch (error) {
      console.error(error);
      this.hasFailed = true;
    }
  }
}

export const opener = new PageOpener();
