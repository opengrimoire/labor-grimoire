import {
  array,
  boolean,
  integer,
  object,
  oneOf,
  string,
  text,
  variant,
  type Infer,
  type Schema,
} from "$lib/backend/schema";

/** Version of the messages. It matches `VERSION` in `crates/lg-host/src/message.rs`. */
export const VERSION = 1;

/** The browsers that the app has a name for. It matches `Browser` in `crates/lg-app/src/extension.rs`. */
export const BROWSERS = ["chrome", "chromium", "brave", "edge"] as const;
export type Browser = (typeof BROWSERS)[number];

/** Why the app did not do something. It matches `Failure` in `crates/lg-host/src/message.rs`. */
export const FAILURES = [
  "closed",
  "old_app",
  "old_extension",
  "unreadable",
  "too_large",
  "not_kept",
  "refused",
  "not_ready",
  "no_job",
  "changed",
  "full",
] as const;

/** The browser cannot start the program of the app, so nobody answered. */
export const UNCONNECTED = "unconnected";
export type Failure = (typeof FAILURES)[number] | typeof UNCONNECTED;

const outcome = variant("is", {
  done: object({ is: oneOf("done"), value: (value) => value }),
  waits: object({ is: oneOf("waits") }),
  failed: object({ is: oneOf("failed"), why: oneOf(...FAILURES, UNCONNECTED) }),
});

/** What happened to a request. */
export type Outcome = Infer<typeof outcome>;

/** Reads an answer that the worker gives to the popup. */
export const readOutcome: Schema<Outcome> = outcome;

/** Reads an answer of the app. */
export const answer = object({ version: integer, id: integer, result: outcome });

/** The app, as it says hello. */
export const hello = object({ app: string });

/** The job that a page shows. It is what the script in the page answers. */
const fields = {
  text: string,
  title: string,
  company: string,
  place: string,
  salary: string,
  contract: string,
  /** A day, or an empty text. */
  posted: text(/^(?:\d{4}-\d{2}-\d{2})?$/u, "a day"),
};
export const pageJob = object(fields);
export type PageJob = Infer<typeof pageJob>;

/** A job with the address of its page. It matches `FoundJob` in `crates/lg-host/src/message.rs`. */
const foundJob = { address: string, ...fields };
export type FoundJob = PageJob & { readonly address: string };

const request = variant("ask", {
  hello: object({ ask: oneOf("hello") }),
  save_job: object({ ask: oneOf("save_job"), ...foundJob }),
});

/** What the popup asks the worker for. */
export type Request = Infer<typeof request>;

/** Reads a request of the popup. */
export const readRequest: Schema<Request> = request;

/** What the extension asks the app for. It matches `Ask` in `crates/lg-app/src/browser.rs`. */
export type Ask =
  { readonly ask: "hello"; readonly browser: Browser | null } | Exclude<Request, { readonly ask: "hello" }>;

/** The app has the job. It matches `Saved` in `crates/lg-app/src/browser.rs`. */
export const saved = object({
  job: object({ id: string, title: string, company: string, is_here: boolean }),
  /** The job was not there before. */
  is_new: boolean,
});

/** How a field is answered. It matches `Input` in `crates/lg-forms/src/kind.rs`. */
export const INPUTS = ["text", "long_text", "choice", "choices", "checkbox", "date", "file"] as const;

/** A question of a form. It matches `Question` in `crates/lg-forms/src/kind.rs`. */
export const question = object({
  section: string,
  label: string,
  description: string,
  options: array(string),
  input: oneOf(...INPUTS),
  is_required: boolean,
  is_cut: boolean,
});
export type Question = Infer<typeof question>;

/** The form that a page shows. It is what the script in the page answers. */
export const pageForm = variant("is", {
  form: object({
    is: oneOf("form"),
    /** The number of this reading. Only the last one can be filled. */
    id: integer,
    questions: array(question),
    /** Other sites with a part of this page. The form can be in one of them. */
    frames: array(string),
  }),
  too_big: object({ is: oneOf("too_big") }),
});
export type PageForm = Infer<typeof pageForm>;
