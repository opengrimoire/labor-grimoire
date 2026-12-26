import type { Schema } from "$lib/backend/schema";
import { nullable } from "$lib/backend/schema";
import { closedSite } from "./closed-sites";
import { isGone } from "./groups";
import { choices, fillResult, hello, pageJob, readOutcome, saved, UNCONNECTED } from "./messages";
import type {
  Choice,
  Failure,
  FilledForm,
  FillResult,
  FoundJob,
  LeftField,
  Outcome,
  Request,
} from "./messages";

/** The most bytes of a posting. It matches `LONGEST_POSTING` in `lg-jobs`. */
export const LONGEST_POSTING = 100_000;

/** Why a form was not filled, or a field was not written. */
export type Problem = Failure | Exclude<FillResult["is"], "filled" | "undone" | "elsewhere"> | "not_allowed";

/** What runs in a filled form: the positions of accepted proposals, or the undo. */
type Running = number | "undo";

/** What a page has instead of a new job. */
type NoNewJob = "known" | "unread" | "too_large";

/** What the popup shows. */
export type View =
  | { readonly is: "looking" }
  /** The app wrote a newer extension than this one. */
  | { readonly is: "old" }
  /** The site forbids programs, so the person copies the text. */
  | { readonly is: "closed_site"; readonly site: string }
  /** The page has no text that can be a job, or the browser does not let the extension read it. */
  | { readonly is: "unread" }
  | { readonly is: "failed"; readonly why: Failure }
  | {
      readonly is: "found";
      readonly job: FoundJob;
      /** The applications that the form of the page can belong to. */
      readonly jobs: readonly Choice[];
      /** The app is closed, so the job will wait for it. */
      readonly willWait: boolean;
      readonly isSaving: boolean;
      readonly failure: Failure | undefined;
    }
  | { readonly is: "saved"; readonly job: Choice; readonly isNew: boolean }
  /** The app is closed. It takes the job when it opens. */
  | { readonly is: "waits" }
  /** The person says which application the form belongs to. */
  | {
      readonly is: "choose";
      readonly jobs: readonly Choice[];
      readonly chosen: Choice | undefined;
      readonly page: NoNewJob | undefined;
      readonly isFilling: boolean;
      /** The site that has the form, when the person has to allow it first. */
      readonly site: string | undefined;
      readonly problem: Problem | undefined;
    }
  | {
      readonly is: "filled";
      readonly form: FilledForm;
      readonly running: readonly Running[];
      readonly problem: Problem | undefined;
    }
  /** The form has what it had before, but not these fields. */
  | { readonly is: "undone"; readonly job: string; readonly left: readonly LeftField[] };

/** What the popup needs from the browser. */
export interface Browser {
  /** The tab under the popup. */
  readonly tab: () => Promise<number | undefined>;
  /** The address of the page, when the browser tells it. */
  readonly address: () => Promise<string | undefined>;
  /** What the page answers about its job. */
  readonly readJob: () => Promise<unknown>;
  /** Asks the worker, which has the line to the app. */
  readonly send: (request: Request) => Promise<unknown>;
  /** Lets the browser ask the person whether the extension can work on a site. */
  readonly allow: (site: string) => Promise<boolean>;
  /** Tells the worker that the marks on the page stay only while this popup is open. */
  readonly holdMarks: (tab: number) => void;
  /** Whether the app wrote a newer extension. */
  readonly isOld: () => Promise<boolean>;
}

/** Reads the address of a page that can have a job. */
function pageAddress(address: string | undefined): URL | undefined {
  const url = address === undefined ? null : URL.parse(address);
  return url && ["http:", "https:"].includes(url.protocol) ? url : undefined;
}

function choosing(
  jobs: readonly Choice[],
  chosen: Choice | undefined,
  page?: NoNewJob,
): View & { readonly is: "choose" } {
  return { is: "choose", jobs, chosen, page, isFilling: false, site: undefined, problem: undefined };
}

/** The popup, from the press on the button until the job is saved or the form is filled. */
export class Popup {
  readonly #browser: Browser;
  #tab: number | undefined;
  #address = "";
  #view = $state.raw<View>({ is: "looking" });

  constructor(browser: Browser) {
    this.#browser = browser;
  }

  get view(): View {
    return this.#view;
  }

  /** Looks at the page and at the app. */
  async open(): Promise<void> {
    const [isOld, address, tab] = await Promise.all([
      this.#browser.isOld(),
      this.#browser.address(),
      this.#browser.tab(),
    ]);
    if (isOld) {
      this.#view = { is: "old" };
      return;
    }
    const page = pageAddress(address);
    const site = page && closedSite(page);
    if (site !== undefined) {
      this.#view = { is: "closed_site", site };
      return;
    }
    const why = await this.#reach();
    // A job can wait for a closed app. Nothing helps in the other cases.
    if (why !== undefined && why !== "closed") {
      this.#view = { is: "failed", why };
      return;
    }
    if (!page) {
      this.#view = { is: "unread" };
      return;
    }
    this.#tab = tab;
    this.#address = page.href;
    this.#view = (await this.#lastFill()) ?? (await this.#start(why === "closed"));
  }

  /** Saves the job with the title and the company that the person sees. */
  async save(title: string, company: string): Promise<void> {
    const view = this.#view;
    if (view.is !== "found" || view.isSaving) return;
    const job = { ...view.job, title: title.trim(), company: company.trim() };
    this.#view = { ...view, job, isSaving: true, failure: undefined };
    const answer = await this.#read(saved, { ask: "save_job", ...job });
    if (answer.is === "done") this.#view = { is: "saved", job: answer.value.job, isNew: answer.value.is_new };
    else if (answer.is === "waits") this.#view = { is: "waits" };
    else this.#view = { ...view, job, failure: answer.why };
  }

  /** Reads the page as a new job, because it is not the one that the app found. */
  async toAnotherJob(): Promise<void> {
    const view = this.#view;
    if (view.is !== "choose" || view.page !== "known" || view.isFilling) return;
    const found = await this.#look(view.jobs, false);
    if (this.#view !== view) return;
    this.#view =
      found.is === "found" ? found : { ...view, page: found.is === "failed" ? "too_large" : "unread" };
  }

  /** Goes on to the form of the page. The person sees what a fill does before it starts. */
  async toForm(): Promise<void> {
    const view = this.#view;
    if (view.is === "found" && !view.isSaving) this.#view = choosing(view.jobs, undefined);
    else if (view.is === "saved") this.#view = choosing([view.job], view.job);
    else if (view.is === "undone" || (view.is === "filled" && view.running.length === 0)) {
      const id = view.is === "undone" ? view.job : view.form.job.id;
      const jobs = await this.#jobs();
      if (this.#view !== view) return;
      this.#view =
        typeof jobs === "string"
          ? { is: "failed", why: jobs }
          : choosing(
              jobs,
              jobs.find((job) => job.id === id),
            );
    }
  }

  choose(job: Choice): void {
    const view = this.#view;
    if (view.is !== "choose" || view.isFilling) return;
    this.#view = { ...view, chosen: job, problem: undefined };
  }

  /** Fills the form of the page with the chosen application. */
  async fill(): Promise<void> {
    const view = this.#view;
    if (view.is !== "choose" || view.isFilling || !view.chosen || this.#tab === undefined) return;
    this.#view = { ...view, isFilling: true, problem: undefined };
    const { id, title, company } = view.chosen;
    const job = { id, title, company };
    const { site } = view;
    if (site === undefined) {
      this.#view = this.#after(view, await this.#read(fillResult, { ask: "fill", tab: this.#tab, job }));
      return;
    }
    // The question of the browser can close this popup, so the worker already knows what comes after it. The browser
    // asks only right after a press, so nothing waits before it.
    const filled = this.#read(fillResult, { ask: "fill_allowed", tab: this.#tab, job, site });
    const isAllowed = await this.#browser.allow(site).catch((error: unknown) => {
      console.error(error);
      return false;
    });
    this.#view = isAllowed ? this.#after(view, await filled) : { ...view, problem: "not_allowed" };
  }

  /** What the popup shows after a fill of the form of the page. */
  #after(view: View & { readonly is: "choose" }, answer: Answer<FillResult>): View {
    if (answer.is === "done" && answer.value.is === "elsewhere")
      return { ...view, site: answer.value.site, problem: undefined };
    const result = this.#changed(answer);
    return typeof result === "string" ? { ...view, problem: result } : result;
  }

  /** Writes the proposal of a field, because the person accepts it. */
  async use(position: number): Promise<void> {
    await this.#run(position, (tab) => ({ ask: "use", tab, position }));
  }

  /** Keeps the answer that the person wrote in a field, for other forms. */
  async keep(position: number): Promise<void> {
    await this.#run(position, (tab) => ({ ask: "keep", tab, position }));
  }

  /** Brings back what the fields had. */
  async undo(): Promise<void> {
    await this.#run("undo", (tab) => ({ ask: "undo", tab }));
  }

  /** Moves the page to a field. */
  async goTo(position: number): Promise<void> {
    if (this.#view.is === "filled" && this.#tab !== undefined)
      await this.#ask({ ask: "go_to", tab: this.#tab, position });
  }

  /** Runs a change of the filled form. A second one waits in the worker, and nothing starts after an undo. */
  async #run(what: Running, request: (tab: number) => Request): Promise<void> {
    const view = this.#view;
    if (view.is !== "filled" || this.#tab === undefined) return;
    if (view.running.includes(what) || view.running.includes("undo")) return;
    this.#view = { ...view, running: [...view.running, what], problem: undefined };
    const result = await this.#change(request(this.#tab));
    const now = this.view;
    if (now.is !== "filled") return;
    const running = now.running.filter((one) => one !== what);
    if (typeof result === "string") this.#view = { ...now, running, problem: result };
    else this.#view = result.is === "filled" ? { ...now, form: result.form, running } : result;
  }

  /** Asks for a change of the form, and says what the page has after it or why it has not. */
  async #change(request: Request): Promise<Changed> {
    return this.#changed(await this.#read(fillResult, request));
  }

  #changed(answer: Answer<FillResult>): Changed {
    if (answer.is !== "done") return answer.is === "waits" ? "closed" : answer.why;
    return this.#shown(answer.value);
  }

  #shown(result: FillResult): Changed {
    if (result.is === "filled") return { is: "filled", form: result, running: [], problem: undefined };
    if (result.is === "undone") return { is: "undone", job: result.job, left: result.left };
    return result.is === "elsewhere" ? "no_form" : result.is;
  }

  /** What an earlier popup left in the page, also when it still runs. */
  async #lastFill(): Promise<View | undefined> {
    if (this.#tab === undefined) return undefined;
    // A fill can still run for a popup that closed. Its marks have to stay for this one.
    this.#browser.holdMarks(this.#tab);
    const answer = await this.#read(nullable(fillResult), { ask: "filled", tab: this.#tab });
    if (answer.is !== "done" || answer.value === null) return undefined;
    const shown = this.#shown(answer.value);
    if (typeof shown === "string" || (shown.is === "filled" && isGone(shown.form))) return undefined;
    return shown;
  }

  async #start(isClosed: boolean): Promise<View> {
    const jobs = isClosed ? [] : await this.#jobs();
    if (typeof jobs === "string") return { is: "failed", why: jobs };
    const here = jobs.filter((job) => job.is_here);
    if (here.length === 1) return choosing(jobs, here[0], "known");
    const view = await this.#look(jobs, isClosed);
    if (view.is === "found" || jobs.length === 0) return view;
    // A page with only a form has no text of a job.
    return choosing(jobs, undefined, view.is === "failed" ? "too_large" : "unread");
  }

  async #jobs(): Promise<readonly Choice[] | Failure> {
    const answer = await this.#read(choices, { ask: "jobs", address: this.#address });
    if (answer.is === "done") return answer.value;
    return answer.is === "waits" ? "closed" : answer.why;
  }

  async #look(jobs: readonly Choice[], willWait: boolean): Promise<View> {
    try {
      const page = pageJob(await this.#browser.readJob(), "page");
      if (page.text.trim() === "") return { is: "unread" };
      if (new TextEncoder().encode(page.text).length > LONGEST_POSTING)
        return { is: "failed", why: "too_large" };
      const job = { address: this.#address, ...page };
      return { is: "found", job, jobs, willWait, isSaving: false, failure: undefined };
    } catch (error) {
      // A page of the browser, a document or a page that went away.
      console.info(error);
      return { is: "unread" };
    }
  }

  /** Asks whether the app is there. It returns why not. */
  async #reach(): Promise<Failure | undefined> {
    const answer = await this.#read(hello, { ask: "hello" });
    if (answer.is === "done") return undefined;
    return answer.is === "waits" ? "closed" : answer.why;
  }

  /** Asks the worker, and reads the answer. It never fails: a line that breaks is an answer too. */
  async #read<T>(schema: Schema<T>, request: Request): Promise<Answer<T>> {
    const outcome = await this.#ask(request);
    if (outcome.is !== "done") return outcome;
    try {
      return { is: "done", value: schema(outcome.value, request.ask) };
    } catch (error) {
      console.error(error);
      return { is: "failed", why: "unreadable" };
    }
  }

  async #ask(request: Request): Promise<Outcome> {
    try {
      return readOutcome(await this.#browser.send(request), "outcome");
    } catch (error) {
      console.error(error);
      return { is: "failed", why: UNCONNECTED };
    }
  }
}

type Answer<T> = Exclude<Outcome, { readonly is: "done" }> | { readonly is: "done"; readonly value: T };

/** What the page has after a change of its form, or why the change did not happen. */
type Changed = (View & { readonly is: "filled" | "undone" }) | Problem;
