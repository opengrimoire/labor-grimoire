import { preferences } from "$lib/app/preferences.svelte";
import { CoreError, type Backend, type Change, type Profile, type ProfileView } from "$lib/backend";

/** Tells what to ask for, from the profile as it is when the step has its turn. An empty list asks for nothing. */
export type Wish = (profile: Profile) => readonly Change[];

/** One thing to ask of the core, after everything before it. */
interface Step {
  wish: Wish | "undo" | "redo" | "profile";
  readonly writing: string | undefined;
  readonly done: Promise<boolean>;
  readonly finish: (isDone: boolean) => void;
}

/** A text that the core could not store yet. */
interface Late extends Step {
  readonly wish: Wish;
  readonly writing: string;
}

/** Whether the person has written nothing and brought no file. Preferences such as the languages do not count. */
function isEmpty({ profile, reviews }: ProfileView["dossier"]): boolean {
  const { person, introductions, entries, facts } = profile;
  const { links, ...details } = person;
  const lists = [reviews, links, introductions, entries, facts];
  return lists.every(({ length }) => length === 0) && Object.values(details).every((text) => !text);
}

/** The profile on the screen. The core owns it, and this is its last answer. */
export class ProfileStore {
  view = $state.raw<ProfileView>();
  /** The last change did not happen. What the person wrote is still in its field. */
  hasFailed = $state(false);
  /** Grows with each undo and redo. A field that is being written shows the text of the core again. */
  turn = $state(0);
  /** The person has a profile, or chose to write one. It stays so until the app closes, also after an undo. */
  hasStarted = $state(false);
  #backend: Backend | undefined;
  readonly #waiting: Step[] = [];
  /** Texts that are not stored, for example because the disk is full. They go before everything that comes later. */
  #late = $state.raw<readonly Late[]>([]);
  #isWorking = false;

  /** Undo has something to take back, also a text that is not stored yet. */
  get canUndo(): boolean {
    return this.#late.length > 0 || this.view?.can_undo === true;
  }

  get canRedo(): boolean {
    return this.#late.length === 0 && this.view?.can_redo === true;
  }

  /** Reads the profile. After a failure the page can ask for it again. */
  async load(backend: Backend | undefined = this.#backend): Promise<void> {
    this.#backend = backend;
    try {
      this.#show(await backend?.profile());
    } catch (error) {
      console.error(error);
    }
  }

  /**
   * Asks for a change, after all earlier ones. Gives whether it happened.
   *
   * A text that cannot be stored now is tried again before each later step. Its answer comes when it is stored, or when
   * undo takes it back.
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

  /** The person writes the profile without a file. */
  start(): void {
    this.hasStarted = true;
  }

  /**
   * Reads a file, or a pasted text, into the profile. Gives whether something in it was new.
   *
   * @param data - The bytes as Base64.
   * @throws {CoreError} The core cannot read or store it. The profile is then as before.
   */
  async receive(name: string, data: string): Promise<boolean> {
    if (!this.#backend) throw new Error("the core is not there yet");
    let review: string | null;
    try {
      // It takes some seconds, and the person can write meanwhile, so it does not stand in the way of the steps.
      ({ review } = await this.#backend.receive(name, data));
    } catch (error) {
      if (error instanceof CoreError && error.problem.kind === "not_kept") preferences.lost(error);
      throw error;
    }
    if (review === null) return false;
    // The answer can be older than the text that the person wrote meanwhile, so the page asks again in its turn.
    await this.#add("profile");
    this.#kept();
    return true;
  }

  /** Ends when nothing waits. Gives whether everything that the person wrote is stored. */
  async rest(): Promise<boolean> {
    await this.#add(() => []);
    return this.#late.length === 0 && !this.hasFailed;
  }

  #show(view: ProfileView | undefined): void {
    this.view = view;
    if (view && !isEmpty(view.dossier)) this.hasStarted = true;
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
    for (let step = this.#waiting.shift(); step; step = this.#waiting.shift()) await this.#take(step);
    this.#isWorking = false;
  }

  /** Does one step, after the texts that are still not stored. */
  async #take(step: Step): Promise<void> {
    const { wish, writing, finish } = step;
    const last = this.#late.at(-1);
    if (wish === "undo" && last) {
      this.#late = this.#late.slice(0, -1);
      this.turn += 1;
      last.finish(false);
      finish(true);
      return;
    }
    const late = typeof wish === "function" && writing !== undefined ? { ...step, wish, writing } : undefined;
    if (late && last?.writing === late.writing) {
      // Only the newest text of the same writing counts.
      void late.done.then(last.finish);
      this.#late = [...this.#late.slice(0, -1), late];
      await this.#storeLate();
      return;
    }
    const isFree = await this.#storeLate();
    const result = isFree || wish === "profile" ? await this.#do(step) : "not_kept";
    if (late && result === "not_kept") this.#late = [...this.#late, late];
    else finish(result === "done");
  }

  /** Tries again to store what is late, from the oldest on. Gives whether nothing is late any more. */
  async #storeLate(): Promise<boolean> {
    for (const late of this.#late) {
      const result = await this.#do(late);
      if (result === "not_kept") return false;
      this.#late = this.#late.slice(1);
      late.finish(result === "done");
      this.#kept();
    }
    return true;
  }

  #kept(): void {
    if (this.#late.length === 0) preferences.kept();
  }

  async #do({ wish, writing }: Step): Promise<"done" | "not_kept" | "failed"> {
    if (!this.#backend || !this.view) return "failed";
    try {
      if (wish === "profile") {
        this.#show(await this.#backend.profile());
        return "done";
      }
      if (typeof wish === "string") {
        this.#show((await this.#backend[wish]()).view);
        this.turn += 1;
      } else {
        const changes = wish(this.view.dossier.profile);
        if (changes.length === 0) return "done";
        this.#show(await this.#backend.change(changes, writing));
      }
      this.hasFailed = false;
      this.#kept();
      return "done";
    } catch (error) {
      console.error(error);
      if (error instanceof CoreError && error.problem.kind === "not_kept") {
        preferences.lost(error);
        return "not_kept";
      }
      if (wish !== "profile") this.hasFailed = true;
      return "failed";
    }
  }
}

export const profile = new ProfileStore();
