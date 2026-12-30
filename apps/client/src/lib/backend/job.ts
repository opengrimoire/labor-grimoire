import { LANGUAGES, profileView, type Language } from "./profile";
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

/** Requirements that can exclude a person. They match `Condition` in `crates/lg-jobs/src/requirement.rs`. */
export const CONDITIONS = [
  "schedule",
  "place",
  "permission",
  "language",
  "license",
  "education",
  "years",
  "age",
  "gender",
] as const;
export type Condition = (typeof CONDITIONS)[number];

/** They match `Weight` in `crates/lg-jobs/src/requirement.rs`. */
export const WEIGHTS = ["required", "wanted"] as const;
export type Weight = (typeof WEIGHTS)[number];

/** Fields of a job with words. They match `Field` in `crates/lg-jobs/src/job.rs`. */
export const JOB_FIELDS = ["title", "company", "place", "salary", "contract"] as const;
export type JobField = (typeof JOB_FIELDS)[number];

/** What the person says about a line of the CV. They match `Decision` in `crates/lg-jobs/src/plan.rs`. */
export const DECISIONS = ["keep", "leave_out", "automatic"] as const;
export type Decision = (typeof DECISIONS)[number];

/** How many pages the CV may have. They match `Length` in `crates/lg-jobs/src/plan.rs`. */
export const LENGTHS = ["one", "two", "three"] as const;
export type Length = (typeof LENGTHS)[number];

/** Signs of a scam. They match the ones that `Sign::is_of_scams` names in `crates/lg-jobs/src/warning.rs`. */
export const SCAM_SIGNS = ["fee", "move_money", "bank_data", "easy_money"] as const;
export type ScamSign = (typeof SCAM_SIGNS)[number];

/** Limits on who can apply. They match the other values of `Sign` in `crates/lg-jobs/src/warning.rs`. */
export const LIMIT_SIGNS = [
  "age",
  "gender",
  "marital_status",
  "pregnancy",
  "health",
  "religion",
  "origin",
] as const;
export type LimitSign = (typeof LIMIT_SIGNS)[number];

/** Places with a labor law that the app can cite. They match `Region` in `crates/lg-jobs/src/warning.rs`. */
export const REGIONS = ["mexico"] as const;
export type Region = (typeof REGIONS)[number];

/** Where an application is. They match `Shown` in `crates/lg-core/src/life.rs`. */
export const STATES = ["needs_you", "ready", "preparing", "saved", "talking", "sent", "closed"] as const;
export type JobState = (typeof STATES)[number];

/** What the person can say about an application. They match `Action` in `crates/lg-core/src/life.rs`. */
export const ACTIONS = ["prepare", "send", "talk", "close", "back"] as const;
export type JobAction = (typeof ACTIONS)[number];

/** Why the app could not make the documents. They match `Failed` in `crates/lg-core/src/life.rs`. */
export const FAILURES = ["signs", "document", "full", "file"] as const;
export type JobFailure = (typeof FAILURES)[number];

/** How an application ended. They match `Outcome` in `crates/lg-core/src/life.rs`. */
export const OUTCOMES = ["offer_accepted", "offer_declined", "rejected", "withdrawn", "no_answer"] as const;
export type Outcome = (typeof OUTCOMES)[number];

const sign = oneOf(...SCAM_SIGNS, ...LIMIT_SIGNS);
const day = text(/^\d{4}-\d{2}-\d{2}$/u, "a day");
export const steps = { can_undo: boolean, can_redo: boolean };

/** Reads `Steps` in `crates/lg-app/src/session.rs`. */
export const stepsView = object(steps);

const about = object({
  title: string,
  company: string,
  place: string,
  salary: string,
  contract: string,
  posted: nullable(day),
  /** Where the person applies: a page, or `mailto:` with an email address. It is empty when nobody said it. */
  address: string,
  language: oneOf(...LANGUAGES),
});

/** The parts of `JobRow`, which other views have too. */
export const ofRow = {
  id: string,
  added: day,
  opening: string,
  about,
  state: oneOf(...STATES),
  /** What the person can say about it now. */
  can: array(oneOf(...ACTIONS)),
  failed: nullable(oneOf(...FAILURES)),
  sent: nullable(day),
  /** The day to write to the employer again. */
  next: nullable(day),
  closed: nullable(object({ outcome: oneOf(...OUTCOMES), on: day })),
};

/** Reads `JobRow` in `crates/lg-app/src/job.rs`. */
export const jobRow = object(ofRow);

/** Reads the list as `JobsView` in `crates/lg-app/src/job.rs` writes it. */
export const jobsView = object({ jobs: array(jobRow), ...steps });

const requirement = object({
  id: string,
  text: string,
  condition: nullable(oneOf(...CONDITIONS)),
  weight: oneOf(...WEIGHTS),
  relevant: boolean,
  is_confirmed: boolean,
});

/** Reads a job as `JobView` in `crates/lg-app/src/job.rs` writes it. */
export const jobView = object({
  ...ofRow,
  requirements: array(requirement),
  pieces: array(object({ text: string, requirements: array(string), warnings: array(sign) })),
  warnings: array(object({ sign, text: string })),
  region: nullable(oneOf(...REGIONS)),
  lines: array(string),
  /** The addresses in the posting. */
  addresses: array(string),
  /** The other jobs of the company. Nothing here stops the person. */
  others: object({
    /** Jobs with the same title. */
    alike: array(string),
    /** Jobs where the person applied. */
    applied: array(string),
    /** How many applications are open there with this one, when they are many. */
    at_once: nullable(integer),
  }),
  ...steps,
});

/** Reads `AddedJob` in `crates/lg-app/src/job.rs`. */
export const addedJob = object({ view: jobView, is_new: boolean });

/** Reads `FoundJob` in `crates/lg-host/src/message.rs`. An empty text is unknown. */
const foundJob = object({
  address: string,
  text: string,
  title: string,
  company: string,
  place: string,
  salary: string,
  contract: string,
  posted: string,
});

/** Reads `LinkedJob` in `crates/lg-app/src/link.rs`. */
export const linkedJob = variant("kind", {
  known: object({ kind: oneOf("known"), id: string }),
  found: object({ kind: oneOf("found"), job: foundJob }),
});

/** Reads `Rows` in `crates/lg-app/src/application.rs`. */
export const rows = object({ jobs: array(jobRow), ...steps });

/** Reads `Progress` in `crates/lg-app/src/prepare.rs`. */
export const progress = object({
  number: integer,
  jobs: array(jobRow),
  from_browser: boolean,
  companies: boolean,
});

/**
 * Reads `Moved` in `crates/lg-app/src/session.rs`. The job is `null` when the step was one of the profile or of several
 * applications, which `applications` names. `library` says that the saved answers are other ones now, and `companies` that
 * the person follows other companies.
 */
export const moved = object({
  view: profileView,
  job: nullable(string),
  applications: array(string),
  library: boolean,
  companies: boolean,
});

export type JobsView = Infer<typeof jobsView>;
export type JobRow = JobsView["jobs"][number];
export type JobView = Infer<typeof jobView>;
export type JobRequirement = Infer<typeof requirement>;
export type JobWarning = JobView["warnings"][number];
export type AddedJob = Infer<typeof addedJob>;
export type FoundJob = Infer<typeof foundJob>;
export type LinkedJob = Infer<typeof linkedJob>;
export type Rows = Infer<typeof rows>;
export type Progress = Infer<typeof progress>;
export type Moved = Infer<typeof moved>;
export type StepsView = Infer<typeof stepsView>;

/** Something that the person says about applications. It matches `Happened` in `crates/lg-app/src/application.rs`. */
export type Happened =
  | { readonly event: "prepare" | "talk" | "back" }
  /** Without a day it is today. */
  | { readonly event: "send"; readonly on: string | null }
  /** The person sent it on another day than the app says. */
  | { readonly event: "correct"; readonly on: string }
  | { readonly event: "close"; readonly outcome: Outcome; readonly on: string | null };

/** When the person wants to think of an application again. It matches `Remind` in `crates/lg-app/src/application.rs`. */
export type Remind =
  /** `later` is some days after today, because the person wrote to the employer today. */
  { readonly remind: "later" | "never" } | { readonly remind: "on"; readonly day: string };

/** Where a line of the CV moves. */
export type Side = "up" | "down";

/** One correction of a job. It matches `JobChange` in `crates/lg-jobs/src/job.rs`. */
export type JobChange =
  | { readonly change: "write"; readonly field: JobField; readonly text: string }
  | { readonly change: "write_posted"; readonly date: string | null }
  /** An empty text takes the address away. */
  | { readonly change: "write_address"; readonly text: string }
  | { readonly change: "choose_language"; readonly language: Language }
  | {
      readonly change: "add_requirement";
      readonly id: string;
      /** Where the selection starts in the whole text, as JavaScript counts. */
      readonly start: number;
      readonly end: number;
    }
  | { readonly change: "weigh"; readonly id: string; readonly weight: Weight }
  | { readonly change: "count"; readonly id: string; readonly relevant: boolean }
  /** What the person says that answers it. With `null` the app proposes again. */
  | { readonly change: "answer"; readonly id: string; readonly answers: readonly string[] | null }
  /** Adds to what answers a requirement now, also when the app proposed it. */
  | { readonly change: "add_answer" | "drop_answer"; readonly id: string; readonly answer: string }
  | { readonly change: "decide"; readonly id: string; readonly decision: Decision }
  /** Moves a line by one place among the lines of its job or section, which are in the order that the person sees. */
  | { readonly change: "move"; readonly id: string; readonly by: Side; readonly among: readonly string[] }
  /** Without a language, the CV has the one of the posting. */
  | { readonly change: "choose_cv_language"; readonly language: Language | null }
  | { readonly change: "choose_length"; readonly length: Length };
