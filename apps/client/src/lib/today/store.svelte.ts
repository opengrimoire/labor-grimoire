import { steps as shared, Steps } from "$lib/app/steps.svelte";
import {
  CoreError,
  type Backend,
  type FormField,
  type JobRow,
  type Reply,
  type TodayView,
  type Waiting,
} from "$lib/backend";
import { jobs } from "$lib/jobs/store.svelte";
import { today as localDay } from "$lib/ui/calendar";

/** Milliseconds without a change before the app counts again what needs the person. */
const REST = 500;

/** A question on the page. */
export interface Shown {
  /** Its name on the page. It stays the same when other applications ask it too. */
  readonly id: number;
  readonly waiting: Waiting;
}

/** Whether one answer goes to the same place in both. */
function isSameQuestion(one: Waiting, other: Waiting): boolean {
  return one.targets.some(({ job, key }) =>
    other.targets.some((target) => target.job === job && target.key === key),
  );
}

/** What needs the person now. The core decides it, and this has its last answer. */
export class TodayStore {
  view = $state.raw<TodayView>();
  /**
   * The questions on the page. One that has its answer stays until the person leaves the page, so nothing moves under
   * the pointer.
   */
  questions = $state.raw<readonly Shown[]>([]);
  /** The last read did not come. */
  isUnread = $state(false);
  readonly steps: Steps;
  #backend: Backend | undefined;
  readonly #onrow: (row: JobRow) => void;
  #isOnPage = false;
  /** The questions on the page were read after the person came to it. */
  #isFresh = false;
  #lastId = 0;
  #change = 0;
  /** The day of the last read. */
  #day = "";
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** @param onrow - Gets the job of each answer, because a question can be what an application waits for. */
  constructor(steps = new Steps(), onrow: (row: JobRow) => void = () => undefined) {
    this.steps = steps;
    this.#onrow = onrow;
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** How many things need the person. */
  get count(): number {
    if (!this.view) return 0;
    const { questions, letters, failed, ready, again } = this.view;
    return questions.length + letters.length + failed.length + ready.length + again.length;
  }

  async load(): Promise<void> {
    this.isUnread = !(await this.steps.read(() => this.#read()));
  }

  /**
   * Reads again after a change, when nothing else changes for a moment.
   *
   * @param change - A number that grows with each change.
   */
  follow(change: number): void {
    if (change === this.#change) return;
    this.#change = change;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.load(), REST);
  }

  /** Reads again when a new day began, because an application can wait for its day. */
  wake(): void {
    if (this.view && this.#day !== localDay()) void this.load();
  }

  /** The person came to the page. What has its answer is gone then. */
  async enter(): Promise<void> {
    this.#isOnPage = true;
    this.#isFresh = false;
    await this.load();
  }

  leave(): void {
    this.#isOnPage = false;
    this.#isFresh = false;
  }

  /** Answers a question in every application that asks it. */
  async reply({ targets }: Waiting, reply: Reply): Promise<boolean> {
    const isDone = await this.steps.change(async () => {
      const rows = await this.#core.reply(targets, reply);
      rows.jobs.forEach(this.#onrow);
      return rows;
    });
    await this.load();
    return isDone;
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  async #read(): Promise<TodayView> {
    clearTimeout(this.#timer);
    this.#day = localDay();
    const view = await this.#core.today();
    const kept = this.#isOnPage && this.#isFresh ? await this.#keep(view.questions) : [];
    const isThere = (waiting: Waiting): boolean => kept.some((one) => isSameQuestion(one.waiting, waiting));
    const added = view.questions.filter((waiting) => !isThere(waiting));
    this.questions = [...kept, ...added.map((waiting) => ({ id: (this.#lastId += 1), waiting }))];
    this.#isFresh = this.#isOnPage;
    this.view = view;
    return view;
  }

  /** The questions of the page as they are now, in the same order. */
  async #keep(open: readonly Waiting[]): Promise<Shown[]> {
    const taken = new WeakSet<Waiting>();
    const kept: Shown[] = [];
    for (const { id, waiting } of this.questions) {
      const same = open.find((one) => !taken.has(one) && isSameQuestion(one, waiting));
      if (same) {
        taken.add(same);
        kept.push({ id, waiting: same });
        continue;
      }
      const field = await this.#answered(waiting);
      if (field) kept.push({ id, waiting: { ...waiting, field } });
    }
    return kept;
  }

  /** A question that waits no more, with its answer. Nothing when it waits no more for another reason. */
  async #answered({ targets }: Waiting): Promise<FormField | undefined> {
    const [target] = targets;
    if (!target) return undefined;
    try {
      const { fields } = await this.#core.sheet(target.job);
      const field = fields.find(({ key }) => key === target.key);
      return field?.state.is === "open" ? undefined : field;
    } catch (error) {
      // The questions of a deleted job go with it.
      if (!(error instanceof CoreError) || error.problem.kind !== "no_job") throw error;
      return undefined;
    }
  }
}

export const today = new TodayStore(shared, (row) => {
  jobs.update(row);
});
