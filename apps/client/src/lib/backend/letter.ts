import { jobRow, steps } from "./job";
import { LANGUAGES, words, type Language } from "./profile";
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

/** The parts of a letter, in their order. They match `Place` in `crates/lg-core/src/letter.rs`. */
export const PLACES = ["greeting", "purpose", "opening", "lead", "why", "closing", "farewell"] as const;
export type Place = (typeof PLACES)[number];

/** The parts that a person can keep for other letters, as `Place::is_kept` says. */
export const KEPT_PLACES = ["opening", "closing"] as const satisfies readonly Place[];
export type KeptPlace = (typeof KEPT_PLACES)[number];

/** What a form says about a letter. They match `FormAsks` in `crates/lg-app/src/letter.rs`. */
export const FORM_ASKS = ["unknown", "no", "optional", "required"] as const;

const place = oneOf(...PLACES);
const language = oneOf(...LANGUAGES);
const trouble = nullable(oneOf("language", "signs"));

/** Where the words of a part come from. It reads `PartFrom` in `crates/lg-app/src/letter.rs`. */
const from = variant("is", {
  usual: object({ is: oneOf("usual") }),
  here: object({ is: oneOf("here") }),
  kept: object({ is: oneOf("kept"), id: string }),
  nobody: object({ is: oneOf("nobody") }),
});

const fact = object({ id: string, text: string, language, trouble });

/** Reads `LetterView` in `crates/lg-app/src/letter.rs`. */
export const letterView = object({
  row: jobRow,
  language,
  parts: array(object({ place, text: string, language, from, trouble })),
  facts: array(fact),
  paragraphs: array(object({ id: string, place, text: string })),
  more_facts: array(fact),
  words: integer,
  ready: nullable(object({ revision: string, text: string })),
  is_begun: boolean,
  form: oneOf(...FORM_ASKS),
  ...steps,
});

/** Reads `Paragraph` in `crates/lg-core/src/letter.rs`. */
export const paragraph = object({
  id: string,
  place,
  words,
  on: text(/^\d{4}-\d{2}-\d{2}$/u, "a day"),
});

export type Paragraph = Infer<typeof paragraph>;
export type LetterView = Infer<typeof letterView>;
export type LetterPart = LetterView["parts"][number];
export type LetterFact = LetterView["facts"][number];
export type LetterOffer = LetterView["paragraphs"][number];

/** A change of a letter. It matches `LetterChange` in `crates/lg-core/src/letter.rs`. */
export type LetterChange =
  | { readonly change: "write"; readonly place: Place; readonly text: string }
  /** The part has the words of the app again, or nothing. */
  | { readonly change: "reset"; readonly place: Place }
  /** Puts a paragraph that the person keeps in its part. */
  | { readonly change: "take"; readonly id: string }
  /** Keeps the words of a part for other letters. */
  | { readonly change: "keep"; readonly place: Place }
  | { readonly change: "add_fact" | "drop_fact"; readonly id: string }
  /** The letter is the proposal of the app again. */
  | { readonly change: "discard" };

/** A change of the paragraphs that the person keeps. It is a part of `LibraryChange`. */
export type ParagraphChange =
  | {
      readonly change: "add_paragraph";
      readonly place: KeptPlace;
      readonly language: Language;
      readonly text: string;
    }
  /** An empty text takes away the words of one language, and the paragraph goes with its last words. */
  | {
      readonly change: "write_paragraph";
      readonly id: string;
      readonly language: Language;
      readonly text: string;
    };
