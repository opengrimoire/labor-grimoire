import { closedSite } from "./closed-sites";
import { hello, pageJob, readOutcome, saved, UNCONNECTED } from "./messages";
import type { Failure, FoundJob, Outcome, Request } from "./messages";

/** The most bytes of a posting. It matches `LONGEST_POSTING` in `lg-jobs`. */
export const LONGEST_POSTING = 100_000;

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
      /** The app is closed, so the job will wait for it. */
      readonly willWait: boolean;
      readonly isSaving: boolean;
      readonly failure: Failure | undefined;
    }
  | { readonly is: "saved"; readonly title: string; readonly isNew: boolean }
  /** The app is closed. It takes the job when it opens. */
  | { readonly is: "waits" };

/** What the popup needs from the browser. */
export interface Browser {
  /** The address of the page, when the browser tells it. */
  readonly address: () => Promise<string | undefined>;
  /** What the page answers about its job. */
  readonly readJob: () => Promise<unknown>;
  /** Asks the worker, which has the line to the app. */
  readonly send: (request: Request) => Promise<unknown>;
  /** Whether the app wrote a newer extension. */
  readonly isOld: () => Promise<boolean>;
}

/** Reads the address of a page that can have a job. */
function pageAddress(address: string | undefined): URL | undefined {
  const url = address === undefined ? null : URL.parse(address);
  return url && ["http:", "https:"].includes(url.protocol) ? url : undefined;
}

/** The popup, from the press on the button until the job is saved. */
export class Popup {
  readonly #browser: Browser;
  #view = $state.raw<View>({ is: "looking" });

  constructor(browser: Browser) {
    this.#browser = browser;
  }

  get view(): View {
    return this.#view;
  }

  /** Looks at the page and at the app. */
  async open(): Promise<void> {
    const [isOld, address] = await Promise.all([this.#browser.isOld(), this.#browser.address()]);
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
    this.#view = page ? await this.#look(page.href, why === "closed") : { is: "unread" };
  }

  /** Saves the job with the title and the company that the person sees. */
  async save(title: string, company: string): Promise<void> {
    const view = this.#view;
    if (view.is !== "found" || view.isSaving) return;
    const job = { ...view.job, title: title.trim(), company: company.trim() };
    this.#view = { ...view, job, isSaving: true, failure: undefined };
    const outcome = await this.#ask({ ask: "save_job", ...job });
    this.#view = this.#after(outcome, { ...view, job });
  }

  #after(outcome: Outcome, found: View & { is: "found" }): View {
    if (outcome.is === "waits") return { is: "waits" };
    if (outcome.is === "failed") return { ...found, failure: outcome.why };
    try {
      const { job, is_new: isNew } = saved(outcome.value, "saved");
      return { is: "saved", title: job.title, isNew };
    } catch (error) {
      console.error(error);
      return { ...found, failure: "unreadable" };
    }
  }

  async #look(address: string, willWait: boolean): Promise<View> {
    try {
      const page = pageJob(await this.#browser.readJob(), "page");
      if (page.text.trim() === "") return { is: "unread" };
      if (new TextEncoder().encode(page.text).length > LONGEST_POSTING)
        return { is: "failed", why: "too_large" };
      return { is: "found", job: { address, ...page }, willWait, isSaving: false, failure: undefined };
    } catch (error) {
      // A page of the browser, a document or a page that went away.
      console.info(error);
      return { is: "unread" };
    }
  }

  /** Asks whether the app is there. It returns why not. */
  async #reach(): Promise<Failure | undefined> {
    const outcome = await this.#ask({ ask: "hello" });
    if (outcome.is !== "done") return outcome.is === "failed" ? outcome.why : "closed";
    try {
      hello(outcome.value, "hello");
      return undefined;
    } catch (error) {
      console.error(error);
      return "unreadable";
    }
  }

  /** Asks the app. It never fails: a line that breaks is an outcome too. */
  async #ask(request: Request): Promise<Outcome> {
    try {
      return readOutcome(await this.#browser.send(request), "outcome");
    } catch (error) {
      console.error(error);
      return { is: "failed", why: UNCONNECTED };
    }
  }
}
