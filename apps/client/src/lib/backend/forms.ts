import { jobRow, steps } from "./job";
import { paragraph, type ParagraphChange } from "./letter";
import { LANGUAGES } from "./profile";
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
} from "./schema";

/** How a field is answered. They match `Input` in `crates/lg-forms/src/kind.rs`. */
export const INPUTS = ["text", "long_text", "choice", "choices", "checkbox", "date", "file"] as const;
export type Input = (typeof INPUTS)[number];

/** Where the questions come from. They match `Source` in `crates/lg-forms/src/form.rs`. */
export const SOURCES = ["usual", "greenhouse", "page"] as const;

/** The time that a salary pays. They match `Period` in `crates/lg-forms/src/answer.rs`. */
export const PERIODS = ["hour", "day", "week", "fortnight", "month", "year"] as const;
export type Period = (typeof PERIODS)[number];

/** Before or after taxes. They match `Basis` in `crates/lg-forms/src/answer.rs`. */
export const BASES = ["gross", "net"] as const;
export type Basis = (typeof BASES)[number];

const day = text(/^\d{4}-\d{2}-\d{2}$/u, "a day");

const question = object({
  section: string,
  label: string,
  description: string,
  options: array(string),
  input: oneOf(...INPUTS),
  is_required: boolean,
  is_cut: boolean,
});

/** Reads `Value` in `crates/lg-forms/src/answer.rs`. */
const value = variant("is", {
  text: object({ is: oneOf("text"), text: string }),
  options: object({ is: oneOf("options"), options: array(string) }),
  checked: object({ is: oneOf("checked"), checked: boolean }),
  salary: object({
    is: oneOf("salary"),
    cents: integer,
    currency: string,
    period: oneOf(...PERIODS),
    basis: oneOf(...BASES),
  }),
  day: object({ is: oneOf("day"), day }),
  notice: object({ is: oneOf("notice"), days: integer }),
});

const written = variant("as", {
  text: object({ as: oneOf("text"), text: string }),
  options: object({ as: oneOf("options"), options: array(integer) }),
  checked: object({ as: oneOf("checked"), checked: boolean }),
  cv: object({ as: oneOf("cv") }),
  letter: object({ as: oneOf("letter") }),
});

const from = variant("is", {
  here: object({ is: oneOf("here") }),
  profile: object({ is: oneOf("profile") }),
  library: object({ is: oneOf("library"), id: string, question: nullable(string) }),
  documents: object({ is: oneOf("documents") }),
});

const proposal = object({ written, text: string, value: nullable(value), from });

const state = variant("is", {
  ready: object({ is: oneOf("ready"), proposal }),
  look: object({ is: oneOf("look"), proposal }),
  open: object({ is: oneOf("open"), before: nullable(object({ question: string, text: string })) }),
  yours: object({ is: oneOf("yours"), group: string }),
  unknown: object({ is: oneOf("unknown") }),
});

/** What a question asks. The names of the kinds are the ones of `Kind` in `crates/lg-forms/src/kind.rs`. */
const asks = variant("is", {
  known: object({ is: oneOf("known"), kind: string }),
  yours: object({ is: oneOf("yours"), kind: string }),
  follow_up: object({ is: oneOf("follow_up") }),
  unknown: object({ is: oneOf("unknown") }),
});

const scope = variant("is", {
  everywhere: object({ is: oneOf("everywhere") }),
  in: object({ is: oneOf("in"), country: string }),
  unknown: object({ is: oneOf("unknown") }),
});

/** Reads `Field` in `crates/lg-forms/src/plan.rs`. */
const field = object({ key: string, question, asks, scope, state });

/** Reads `SheetView` in `crates/lg-app/src/answers.rs`. */
export const sheetView = object({
  row: jobRow,
  source: oneOf(...SOURCES),
  language: oneOf(...LANGUAGES),
  country: nullable(string),
  is_country_chosen: boolean,
  /** The keys of the questions that a model can help with. */
  for_help: array(string),
  fields: array(field),
  ...steps,
});

const target = object({ job: string, key: string });

/** Reads `TodayView` in `crates/lg-app/src/today.rs`. Each list of jobs has their names. */
export const todayView = object({
  /** The one that most applications ask is first. */
  questions: array(object({ field, language: oneOf(...LANGUAGES), targets: array(target) })),
  /** The applications whose letter the person has to finish. */
  letters: array(string),
  /** The applications whose files the app could not make. */
  failed: array(string),
  /** The applications that wait for nothing. */
  ready: array(string),
  /** The applications whose day to write again came, the oldest day first. */
  again: array(string),
  ...steps,
});

/** Reads `LibraryView` in `crates/lg-app/src/answers.rs`. */
export const libraryView = object({
  answers: array(
    object({
      id: string,
      kind: string,
      country: nullable(string),
      question,
      value,
      on: day,
      part_of: nullable(string),
      text: string,
    }),
  ),
  offers: array(object({ key: string, question, kind: string, country: nullable(string) })),
  /** The newest one is first. */
  paragraphs: array(paragraph),
  ...steps,
});

export type FormQuestion = Infer<typeof question>;
export type Answer = Infer<typeof value>;
export type FormField = Infer<typeof field>;
export type Proposal = Infer<typeof proposal>;
export type SheetView = Infer<typeof sheetView>;
export type Target = Infer<typeof target>;
export type TodayView = Infer<typeof todayView>;
export type Waiting = TodayView["questions"][number];
export type LibraryView = Infer<typeof libraryView>;
export type SavedAnswer = LibraryView["answers"][number];
export type Offer = LibraryView["offers"][number];

/** What the person does with a question. It matches `Reply` in `crates/lg-app/src/answers.rs`. */
export type Reply =
  /** With `here` the answer is only for this application. */
  | { readonly reply: "write"; readonly value: Answer; readonly here: boolean }
  | { readonly reply: "accept" | "clear" };

/** A change of the saved answers. It matches `LibraryChange` in `crates/lg-app/src/answers.rs`. */
export type LibraryChange =
  | { readonly change: "write"; readonly id: string; readonly value: Answer }
  /** Answers one of the offers, by its key. */
  | { readonly change: "add"; readonly key: string; readonly value: Answer }
  /** Forgets an answer or a paragraph. */
  | { readonly change: "remove"; readonly id: string }
  | ParagraphChange;
