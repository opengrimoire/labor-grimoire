import { CoreError, type Backend, type BackupProblem, type BackupView, type Left } from "$lib/backend";

/** Something that stores what the person did, one thing after another. */
interface Store {
  /** Ends when nothing waits. Gives whether everything is stored. */
  rest(): Promise<boolean>;
}

/** Why a work with all data did not happen. */
export type DataProblem = BackupProblem | "unsaved" | "unwritten" | "failed";

/** What the page does with all data at once. */
export type DataState =
  | { readonly is: "idle" }
  | { readonly is: "saving" }
  | { readonly is: "saved"; readonly name: string }
  | { readonly is: "choosing" }
  | { readonly is: "chosen"; readonly backup: BackupView; readonly isPending: boolean }
  | { readonly is: "asked"; readonly isPending: boolean }
  | { readonly is: "left"; readonly parts: readonly Left[] }
  | { readonly is: "failed"; readonly work: "save" | "restore" | "delete"; readonly why: DataProblem };

/** The backup, the way back from it and the empty start. The page loads again after everything changed. */
export class Everything {
  state = $state.raw<DataState>({ is: "idle" });
  #backend: Backend | undefined;
  #stores: readonly Store[] = [];
  #loadAgain: () => void = () => undefined;

  start(backend: Backend, stores: readonly Store[], loadAgain: () => void): void {
    this.#backend = backend;
    this.#stores = stores;
    this.#loadAgain = loadAgain;
  }

  /** Saves everything where the person says. */
  async save(title: string): Promise<void> {
    if (this.state.is === "saving" || this.state.is === "choosing") return;
    this.state = { is: "saving" };
    if (!(await this.#isStored())) {
      this.state = { is: "failed", work: "save", why: "unsaved" };
      return;
    }
    try {
      const name = await this.#core.saveBackup(title);
      this.state = name === null ? { is: "idle" } : { is: "saved", name };
    } catch (error) {
      this.state = { is: "failed", work: "save", why: problemOf(error) };
    }
  }

  /** Lets the person choose a backup, and shows what it has. */
  async choose(title: string): Promise<void> {
    if (this.state.is === "saving" || this.state.is === "choosing") return;
    this.state = { is: "choosing" };
    try {
      const backup = await this.#core.chooseBackup(title);
      this.state = backup === null ? { is: "idle" } : { is: "chosen", backup, isPending: false };
    } catch (error) {
      this.state = { is: "failed", work: "restore", why: problemOf(error) };
    }
  }

  /** Puts the chosen backup in the place of everything. */
  async restore(): Promise<void> {
    if (this.state.is !== "chosen" || this.state.isPending) return;
    this.state = { ...this.state, isPending: true };
    // What the person wrote last goes away too, but it must not arrive after the backup.
    await this.#isStored();
    try {
      await this.#core.restore();
      this.#loadAgain();
    } catch (error) {
      this.state = { is: "failed", work: "restore", why: problemOf(error) };
    }
  }

  /** The person wants to delete everything. */
  ask(): void {
    this.state = { is: "asked", isPending: false };
  }

  /** Deletes everything, after the person said yes. */
  async deleteEverything(): Promise<void> {
    if (this.state.is !== "asked" || this.state.isPending) return;
    this.state = { is: "asked", isPending: true };
    await this.#isStored();
    try {
      const parts = await this.#core.deleteEverything();
      if (parts.length === 0) this.#loadAgain();
      else this.state = { is: "left", parts };
    } catch (error) {
      this.state = { is: "failed", work: "delete", why: problemOf(error) };
    }
  }

  /** Closes a question or a message. A work that began goes on to its end. */
  async leave(): Promise<void> {
    const { state } = this;
    if ((state.is === "chosen" || state.is === "asked") && state.isPending) return;
    // The data is another one now, and the page still shows the old one.
    if (state.is === "left") {
      this.#loadAgain();
      return;
    }
    this.state = { is: "idle" };
    if (state.is === "chosen") await this.#core.leaveBackup();
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the page asked for its data before the core was there");
    return this.#backend;
  }

  async #isStored(): Promise<boolean> {
    // Some fields store their text when the person leaves them.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    const all = await Promise.all(this.#stores.map((store) => store.rest()));
    return all.every(Boolean);
  }
}

function problemOf(error: unknown): DataProblem {
  console.error(error);
  if (!(error instanceof CoreError)) return "failed";
  if (error.problem.kind === "backup") return error.problem.detail;
  return error.problem.kind === "save" ? "unwritten" : "failed";
}

export const everything = new Everything();
