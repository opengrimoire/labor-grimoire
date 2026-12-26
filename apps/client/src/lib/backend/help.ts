import { moved } from "./job";
import { PLACES } from "./letter";
import { LANGUAGES, type FactKind, type Language } from "./profile";
import { array, boolean, integer, nullable, object, oneOf, string, variant, type Infer } from "./schema";

/** What a model can help with. They match `Task` in `crates/lg-ai/src/request.rs`. */
export const HELP_TASKS = ["cv", "requirements", "reword", "translate", "letter", "answer"] as const;
export type HelpTask = (typeof HELP_TASKS)[number];

/** What a mark is about. They match `Kind` in `crates/lg-ai/src/lexicon.rs`. */
export const MARK_KINDS = ["number", "date", "name", "title", "level", "stronger", "personal"] as const;
export type MarkKind = (typeof MARK_KINDS)[number];

/** Why help is not possible. They match `HelpProblem` in `crates/lg-app/src/help.rs`. */
export const HELP_PROBLEMS = [
  "off",
  "gone",
  "old",
  "no_facts",
  "not_for_help",
  "empty",
  "too_long",
  "no_object",
  "unfinished",
  "other_request",
  "wrong_form",
  "nothing",
  "not_enough",
] as const;
export type HelpProblem = (typeof HELP_PROBLEMS)[number];

/** Reads `Help` in `crates/lg-app/src/help.rs`. The text is all that leaves the device. */
export const help = object({
  id: string,
  task: oneOf(...HELP_TASKS),
  text: string,
  is_cut: boolean,
});

const spot = variant("kind", {
  fact: object({ kind: oneOf("fact"), id: string, language: oneOf(...LANGUAGES) }),
  letter: object({ kind: oneOf("letter"), place: oneOf(...PLACES) }),
  answer: object({ kind: oneOf("answer"), key: string }),
  requirement: object({ kind: oneOf("requirement"), start: integer, end: integer, required: boolean }),
  cv: object({ kind: oneOf("cv"), entries: integer, facts: integer, unplaced: integer }),
});

/** The parts of a text that no confirmed fact supports, in units of UTF-16. */
export const helpMarks = array(object({ start: integer, end: integer, kind: oneOf(...MARK_KINDS) }));

/** Reads `Proposal` in `crates/lg-app/src/help.rs`. The position in the list names it. */
export const proposals = array(
  object({ spot, before: string, after: string, marks: helpMarks, facts: array(string) }),
);

/** Reads `HelpStep` in `crates/lg-app/src/help.rs`. With a mark, nothing was used. */
export const helpStep = object({ marks: helpMarks, moved: nullable(moved) });

export type Help = Infer<typeof help>;
export type HelpSpot = Infer<typeof spot>;
export type HelpMark = Infer<typeof helpMarks>[number];
export type HelpProposal = Infer<typeof proposals>[number];
export type HelpStep = Infer<typeof helpStep>;

/** What the person wants help with. It matches `HelpAsk` in `crates/lg-app/src/help.rs`. */
export type HelpAsk =
  | { readonly task: "cv"; readonly review: string }
  | { readonly task: "requirements" | "letter"; readonly job: string }
  /** Without facts, all the ones of the CV for this job. */
  | { readonly task: "reword"; readonly job: string; readonly facts: readonly string[] }
  | { readonly task: "translate"; readonly language: Language; readonly facts: readonly string[] }
  | { readonly task: "answer"; readonly job: string; readonly key: string };

/** Something that the person says is true, so it becomes a fact. It matches `NewTruth` in `crates/lg-app/src/help.rs`. */
export interface NewTruth {
  /** The job, the course or the project that it belongs to, or nothing for the person. */
  readonly entry: string | null;
  readonly fact: FactKind;
  readonly text: string;
}
