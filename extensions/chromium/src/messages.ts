import {
  array,
  boolean,
  integer,
  nullable,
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
  "busy",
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

const chosenJob = object({ id: string, title: string, company: string });

const request = variant("ask", {
  hello: object({ ask: oneOf("hello") }),
  save_job: object({ ask: oneOf("save_job"), ...foundJob }),
  jobs: object({ ask: oneOf("jobs"), address: string }),
  /** Fills the form of a tab. */
  fill: object({ ask: oneOf("fill"), tab: integer, job: chosenJob }),
  /** The same, as soon as the person allows the site that has the form. */
  fill_allowed: object({ ask: oneOf("fill_allowed"), tab: integer, job: chosenJob, site: string }),
  /** Writes a proposal that the person accepts. */
  use: object({ ask: oneOf("use"), tab: integer, position: integer }),
  /** Keeps the answer that the person wrote in a field, for other forms. */
  keep: object({ ask: oneOf("keep"), tab: integer, position: integer }),
  undo: object({ ask: oneOf("undo"), tab: integer }),
  /** What the last fill left in a tab. */
  filled: object({ ask: oneOf("filled"), tab: integer }),
  go_to: object({ ask: oneOf("go_to"), tab: integer, position: integer }),
});

/** What the popup asks the worker for. */
export type Request = Infer<typeof request>;

/** Reads a request of the popup. */
export const readRequest: Schema<Request> = request;

/** What the worker sends to the app as the popup says it. */
type Passed = Extract<Request, { readonly ask: "save_job" | "jobs" }>;

/** What the extension asks the app for. It matches `Ask` in `crates/lg-app/src/browser.rs`. */
export type Ask =
  | Passed
  | { readonly ask: "hello"; readonly browser: Browser | null }
  | { readonly ask: "lists"; readonly questions: readonly Question[] }
  | {
      readonly ask: "plan";
      readonly job: string;
      readonly page: string;
      readonly questions: readonly Question[];
    }
  | {
      readonly ask: "file";
      readonly job: string;
      readonly document: "cv" | "letter";
      readonly kind: "pdf" | "docx";
      readonly revision: string | null;
      readonly part: number;
    }
  /** The person accepts a proposal with the text that they saw. */
  | { readonly ask: "accept"; readonly job: string; readonly key: string; readonly text: string }
  /** The person took back the fill of a page with these fields. */
  | {
      readonly ask: "forget";
      readonly job: string;
      readonly page: string;
      readonly keys: readonly string[];
    }
  | {
      readonly ask: "keep";
      readonly job: string;
      readonly key: string;
      readonly value: PageAnswer;
    };

/** An application that a form can belong to. It matches `Choice` in `crates/lg-app/src/browser.rs`. */
const choice = object({ id: string, title: string, company: string, is_here: boolean });
export type Choice = Infer<typeof choice>;
export const choices = array(choice);

/** The most applications that the app tells. It matches `MOST_JOBS` in `crates/lg-app/src/browser.rs`. */
export const MOST_CHOICES = 50;

/** The app has the job. It matches `Saved` in `crates/lg-app/src/browser.rs`. */
export const saved = object({
  job: choice,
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
    /** The address of the page or the frame, without what comes after its path. */
    page: string,
    questions: array(question),
    /** The file fields that take a Word file and no PDF. */
    docx: array(integer),
    /** Other sites with a part of this page. The form can be in one of them. */
    frames: array(string),
    /** Other sites with a part of this page that nobody can see. */
    hidden_frames: array(string),
    /** Whether this page is part of one of another site, which alone knows if it shows this one. */
    is_inside: boolean,
  }),
  too_big: object({ is: oneOf("too_big") }),
});
export type PageForm = Infer<typeof pageForm>;

/** What goes in a field. It matches `Written` in `crates/lg-forms/src/answer.rs`. */
const written = variant("as", {
  text: object({ as: oneOf("text"), text: string }),
  options: object({ as: oneOf("options"), options: array(integer) }),
  checked: object({ as: oneOf("checked"), checked: boolean }),
  cv: object({ as: oneOf("cv") }),
  letter: object({ as: oneOf("letter") }),
});
export type Written = Infer<typeof written>;

/** What a person wrote in a field. It matches a part of `Value` in `crates/lg-forms/src/answer.rs`. */
const pageAnswer = variant("is", {
  text: object({ is: oneOf("text"), text: string }),
  /** The words of the options. */
  options: object({ is: oneOf("options"), options: array(string) }),
  checked: object({ is: oneOf("checked"), checked: boolean }),
});
export type PageAnswer = Infer<typeof pageAnswer>;
/** Nothing when the extension cannot tell what the field has. */
export const maybeAnswer = nullable(pageAnswer);

/** The lists of a page that have to open. It matches `Lists` in `crates/lg-app/src/browser.rs`. */
export const lists = object({ open: array(integer) });

/** What the app says about each question. It matches `Filling` in `crates/lg-app/src/browser.rs`. */
export const filling = object({
  fields: array(
    variant("is", {
      ready: object({ key: string, is: oneOf("ready"), written, text: string }),
      look: object({ key: string, is: oneOf("look"), written, text: string }),
      open: object({ key: string, is: oneOf("open"), is_reusable: boolean }),
      yours: object({ key: string, is: oneOf("yours"), group: string }),
      unknown: object({ key: string, is: oneOf("unknown") }),
    }),
  ),
});
export type Filling = Infer<typeof filling>;

/** A part of a file. It matches `Part` in `crates/lg-app/src/browser.rs`. */
export const part = object({ name: string, revision: string, parts: integer, data: string });
export type Part = Infer<typeof part>;

/** A file for a field of a page. */
export interface Attachment {
  readonly name: string;
  readonly type: string;
  /** The bytes in base64. */
  readonly data: string;
}

/** An answer on its way to a field. */
export interface Writing {
  /** The position of the question in the form that the page showed. */
  readonly position: number;
  readonly written: Written;
  /** The file, when the answer is one. */
  readonly file?: Attachment;
}

/**
 * How a field is.
 *
 * - `filled`: it has what the extension wrote.
 * - `empty`: it has nothing.
 * - `has_value`: it has something that the extension did not write.
 * - `not_kept`: the page did not take the answer, or changed it.
 * - `by_hand`: the extension cannot write there.
 * - `gone`: the page does not have it any more.
 */
export const FIELD_STATES = ["filled", "empty", "has_value", "not_kept", "by_hand", "gone"] as const;
export type FieldState = (typeof FIELD_STATES)[number];
export const fieldStates = array(oneOf(...FIELD_STATES));
export const positions = array(integer);

/** A field after a fill, for the popup. */
const filledField = object({
  key: string,
  label: string,
  is: oneOf("ready", "look", "open", "yours", "unknown"),
  /** Which kind of question only the person answers, or an empty text. */
  group: string,
  written: nullable(written),
  /** The answer as the person reads it. */
  text: string,
  /** Whether other forms can use what the person writes there, and whether they already do. */
  reuse: oneOf("no", "possible", "kept"),
  /** How the field is. It is nothing for a field that the extension does not look at. */
  state: nullable(oneOf(...FIELD_STATES, "no_file")),
});
export type FilledField = Infer<typeof filledField>;

/** What a fill left in a page, with the fields in the order of the page. */
export const filledForm = object({
  is: oneOf("filled"),
  form: integer,
  /** The name of the page in the app. */
  page: string,
  job: chosenJob,
  /** The file fields that take only a Word file. */
  docx: array(integer),
  fields: array(filledField),
});
export type FilledForm = Infer<typeof filledForm>;

/** A field that an undo left as it was. */
const leftField = object({
  /** The position in the form. */
  position: integer,
  label: string,
});
export type LeftField = Infer<typeof leftField>;

/** What the worker tells the popup about the form of a tab. */
export const fillResult = variant("is", {
  filled: filledForm,
  /** The fields have what they had before the fill with this application, but not the ones with these names. */
  undone: object({ is: oneOf("undone"), job: string, left: array(leftField) }),
  no_form: object({ is: oneOf("no_form") }),
  /** The form is in a frame of this site, which the person has to allow first. */
  elsewhere: object({ is: oneOf("elsewhere"), site: string }),
  too_big: object({ is: oneOf("too_big") }),
  /** The extension cannot work on the page, or the page changed. */
  unread: object({ is: oneOf("unread") }),
});
export type FillResult = Infer<typeof fillResult>;
