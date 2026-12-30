import { preferences } from "$lib/app/preferences.svelte";
import { CoreError, type Backend, type Moved } from "$lib/backend";

/** Which steps are possible, as an answer of the core says. */
interface Possible {
  readonly can_undo: boolean;
  readonly can_redo: boolean;
}

/**
 * Asks the core for something when the step has its turn, and shows the answer. Gives which steps are possible then, or
 * nothing when there was nothing to ask.
 */
export type Work = () => Promise<Possible | undefined>;

/** One thing to ask of the core, after everything before it. */
interface Step {
  work: Work;
  /** Undo first takes back a text that is not stored. */
  readonly kind: "change" | "undo" | "read";
  readonly writing: string | undefined;
  readonly done: Promise<boolean>;
  readonly finish: (isDone: boolean) => void;
}

/** A text that the core could not store yet. */
interface Late extends Step {
  readonly writing: string;
}

/**
 * Everything that the person does, one thing after another: the profile and the jobs have one history in the core, so
 * they share this queue too.
 */
export class Steps {
  /** The last change did not happen. What the person wrote is still in its field. */
  hasFailed = $state(false);
  /** Grows with each change that the core stored, also with an undo. What depends on several things is read again then. */
  changes = $state(0);
  /** Grows with each undo and redo. A field that is being written shows the text of the core again. */
  turn = $state(0);
  /** Goes to the place where an undo or a redo changed something. It runs after the ones that follow. */
  onreturn: (moved: Moved) => void = () => undefined;
  #possible = $state.raw<Possible>({ can_undo: false, can_redo: false });
  #backend: Backend | undefined;
  readonly #waiting: Step[] = [];
  /** Texts that are not stored, for example because the disk is full. They go before everything that comes later. */
  #late = $state.raw<readonly Late[]>([]);
  #isWorking = false;
  #followers: readonly ((moved: Moved) => Promise<void> | void)[] = [];

  /** Undo has something to take back, also a text that is not stored yet. */
  get canUndo(): boolean {
    return this.#late.length > 0 || this.#possible.can_undo;
  }

  get canRedo(): boolean {
    return this.#late.length === 0 && this.#possible.can_redo;
  }

  /** Uses a core, with an answer that it already gave. */
  start(backend: Backend, possible: Possible): void {
    this.#backend = backend;
    this.#possible = possible;
  }

  /** Tells what an undo, a redo or a step of several places changed, before the next step. Gives how to stop. */
  follow(follower: (moved: Moved) => Promise<void> | void): () => void {
    this.#followers = [...this.#followers, follower];
    return () => {
      this.#followers = this.#followers.filter((one) => one !== follower);
    };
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
  change(work: Work, writing?: string): Promise<boolean> {
    const last = this.#waiting.at(-1);
    if (writing !== undefined && last?.writing === writing) {
      last.work = work;
      return last.done;
    }
    return this.#add("change", work, writing);
  }

  /** Reads something in its turn, also while a text is not stored. Gives whether it was possible. */
  read(work: Work): Promise<boolean> {
    return this.#add("read", work);
  }

  undo(): Promise<boolean> {
    return this.#add("undo", () => this.#move("undo"));
  }

  redo(): Promise<boolean> {
    return this.#add("change", () => this.#move("redo"));
  }

  /** Ends when nothing waits. Gives whether everything that the person wrote is stored. */
  async rest(): Promise<boolean> {
    await this.#add("change", () => Promise.resolve(undefined));
    return this.#late.length === 0 && !this.hasFailed;
  }

  /** Tells the ones that follow what one step changed in several places. */
  async tell(moved: Moved): Promise<void> {
    for (const follower of this.#followers) await follower(moved);
  }

  async #move(way: "undo" | "redo"): Promise<Possible> {
    if (!this.#backend) throw new Error("the core is not there yet");
    const moved = await this.#backend[way]();
    await this.tell(moved);
    this.onreturn(moved);
    this.turn += 1;
    return moved.view;
  }

  #add(kind: Step["kind"], work: Work, writing?: string): Promise<boolean> {
    let finish: Step["finish"] = () => undefined;
    const done = new Promise<boolean>((resolve) => {
      finish = resolve;
    });
    this.#waiting.push({ kind, work, writing, done, finish });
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
    const { kind, writing, finish } = step;
    const last = this.#late.at(-1);
    if (kind === "undo" && last) {
      this.#late = this.#late.slice(0, -1);
      this.turn += 1;
      last.finish(false);
      finish(true);
      return;
    }
    const late = writing === undefined ? undefined : { ...step, writing };
    if (late && last?.writing === late.writing) {
      // Only the newest text of the same writing counts.
      void late.done.then(last.finish);
      this.#late = [...this.#late.slice(0, -1), late];
      await this.#storeLate();
      return;
    }
    const isFree = await this.#storeLate();
    const result = isFree || kind === "read" ? await this.#do(step) : "not_kept";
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
      this.stored();
    }
    return true;
  }

  /** The core could store something, so the warning about it goes away when nothing is late. */
  stored(): void {
    if (this.#late.length === 0) preferences.kept();
  }

  async #do({ kind, work }: Step): Promise<"done" | "not_kept" | "failed"> {
    try {
      const possible = await work();
      if (possible) this.#possible = possible;
      if (possible && kind !== "read") {
        this.hasFailed = false;
        this.changes += 1;
        this.stored();
      }
      return "done";
    } catch (error) {
      console.error(error);
      if (error instanceof CoreError && error.problem.kind === "not_kept") {
        preferences.lost(error);
        return "not_kept";
      }
      if (kind !== "read") this.hasFailed = true;
      return "failed";
    }
  }
}

export const steps = new Steps();
