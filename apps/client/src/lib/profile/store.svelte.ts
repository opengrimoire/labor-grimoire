import { preferences } from "$lib/app/preferences.svelte";
import { CoreError, type Backend, type Change, type Profile, type ProfileView } from "$lib/backend";

/** Tells what to ask for, from the profile as it is when the step has its turn. An empty list asks for nothing. */
export type Wish = (profile: Profile) => readonly Change[];

/** One thing to ask of the core, after everything before it. */
interface Step {
  wish: Wish | "undo" | "redo";
  readonly writing: string | undefined;
  readonly done: Promise<boolean>;
  readonly finish: (isDone: boolean) => void;
}

/** The profile on the screen. The core owns it, and this is its last answer. */
export class ProfileStore {
  view = $state.raw<ProfileView>();
  /** The last change did not happen. What the person wrote is still in its field. */
  hasFailed = $state(false);
  /** Grows with each undo and redo. A field that is being written shows the text of the core again. */
  turn = $state(0);
  #backend: Backend | undefined;
  readonly #waiting: Step[] = [];
  #isWorking = false;

  /** Reads the profile. After a failure the page can ask for it again. */
  async load(backend: Backend | undefined = this.#backend): Promise<void> {
    this.#backend = backend;
    try {
      this.view = await backend?.profile();
    } catch (error) {
      console.error(error);
    }
  }

  /**
   * Asks for a change, after all earlier ones. Gives whether it happened.
   *
   * @param writing - Name of the field where the person writes. While a step of the same field waits, only the newest
   * text counts, so writing never waits for the disk.
   */
  change(wish: Wish, writing?: string): Promise<boolean> {
    const last = this.#waiting.at(-1);
    if (writing !== undefined && last?.writing === writing) {
      last.wish = wish;
      return last.done;
    }
    return this.#add(wish, writing);
  }

  undo(): Promise<boolean> {
    return this.#add("undo");
  }

  redo(): Promise<boolean> {
    return this.#add("redo");
  }

  /** Ends when nothing waits. */
  async rest(): Promise<void> {
    await this.#add(() => []);
  }

  #add(wish: Step["wish"], writing?: string): Promise<boolean> {
    let finish: Step["finish"] = () => undefined;
    const done = new Promise<boolean>((resolve) => {
      finish = resolve;
    });
    this.#waiting.push({ wish, writing, done, finish });
    void this.#work();
    return done;
  }

  async #work(): Promise<void> {
    if (this.#isWorking) return;
    this.#isWorking = true;
    for (let step = this.#waiting.shift(); step; step = this.#waiting.shift())
      step.finish(await this.#do(step));
    this.#isWorking = false;
  }

  async #do({ wish, writing }: Step): Promise<boolean> {
    if (!this.#backend || !this.view) return false;
    try {
      if (typeof wish === "string") {
        this.view = await this.#backend[wish]();
        this.turn += 1;
      } else {
        const changes = wish(this.view.dossier.profile);
        if (changes.length === 0) return true;
        this.view = await this.#backend.change(changes, writing);
      }
      this.hasFailed = false;
      preferences.kept();
      return true;
    } catch (error) {
      if (error instanceof CoreError && error.problem.kind === "not_kept") preferences.lost(error);
      else this.hasFailed = true;
      console.error(error);
      return false;
    }
  }
}

export const profile = new ProfileStore();
