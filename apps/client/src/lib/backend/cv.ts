import { LENGTHS } from "./job";
import { LANGUAGES, type FactKind, type Language } from "./profile";
import {
  array,
  boolean,
  integer,
  nullable,
  number,
  object,
  oneOf,
  string,
  variant,
  type Infer,
} from "./schema";
import { DESIGNS } from "./types";

/** What a CV can be saved as. They match `FileKind` in `crates/lg-app/src/cv_file.rs`. */
export const FILE_KINDS = ["pdf", "docx"] as const;
export type FileKind = (typeof FILE_KINDS)[number];

/** They match `ThingKind` in `crates/lg-app/src/cv_view.rs`. */
const THING_KINDS = ["introduction", "entry", "fact"] as const;

/** They match `Answer` in `crates/lg-match/src/cover.rs`. */
const ANSWERS = ["shown", "unclear", "missing"] as const;

const thing = {
  id: string,
  kind: oneOf(...THING_KINDS),
  text: string,
  entry: nullable(string),
};

function plain<const T extends string>(reason: T) {
  return object({ reason: oneOf(reason) });
}

const reason = variant("reason", {
  kept: plain("kept"),
  answers: object({ reason: oneOf("answers"), requirement: string }),
  starred: plain("starred"),
  has_number: plain("has_number"),
  no_gap: plain("no_gap"),
  usual: plain("usual"),
  closest: plain("closest"),
  holds_lines: plain("holds_lines"),
  space: plain("space"),
});

/** In points, from the top left corner of the page. */
const area = object({ x: number, y: number, width: number, height: number });

const page = object({
  width: number,
  height: number,
  svg: string,
  places: array(object({ source: string, areas: array(area) })),
});

const line = object({ ...thing, reasons: array(reason) });
const other = object({ ...thing, is_left_out: boolean });

const coverage = object({
  requirement: string,
  answer: oneOf(...ANSWERS),
  facts: array(string),
  close: array(string),
  is_own: boolean,
});

/** Reads a CV as `CvView` in `crates/lg-app/src/cv_view.rs` writes it. */
export const cvView = object({
  revision: string,
  pages: array(page),
  lines: array(line),
  others: array(other),
  groups: array(array(string)),
  coverage: array(coverage),
  missing_signs: array(object({ sign: string, source: nullable(string) })),
  is_longer: boolean,
  language: oneOf(...LANGUAGES),
  is_language_chosen: boolean,
  length: oneOf(...LENGTHS),
  design: oneOf(...DESIGNS),
});

const difference = nullable(object({ at: integer, expected: string, found: string }));

/** Reads `CvText` in `crates/lg-app/src/cv_file.rs`. */
export const cvText = object({
  text: string,
  difference,
});

/** Reads `SavedCv` in `crates/lg-app/src/cv_file.rs`. */
export const savedCv = object({ revision: string, name: string, difference });

export type CvView = Infer<typeof cvView>;
export type CvPage = Infer<typeof page>;
export type CvLine = Infer<typeof line>;
export type CvOther = Infer<typeof other>;
export type Reason = Infer<typeof reason>;
export type Coverage = Infer<typeof coverage>;
export type CvText = Infer<typeof cvText>;
export type SavedCv = Infer<typeof savedCv>;

/** A fact that the person writes because a requirement has none. It matches `NewAnswer` in `crates/lg-app/src/job.rs`. */
export interface NewAnswer {
  readonly requirement: string;
  readonly id: string;
  /** The job or study where it belongs, or `null` when it belongs to the person. */
  readonly entry: string | null;
  readonly fact: FactKind;
  readonly language: Language;
  readonly text: string;
}
