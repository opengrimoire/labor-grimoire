import {
  array,
  boolean,
  integer,
  nullable,
  object,
  oneOf,
  optional,
  record,
  string,
  text,
  variant,
  type Infer,
} from "./schema";

/** Languages of the interface and of the documents. They match `Language` in `crates/lg-core/src/language.rs`. */
export const LANGUAGES = ["es", "en"] as const;
export type Language = (typeof LANGUAGES)[number];

/** They match `EntryKind` in `crates/lg-core/src/profile.rs`. */
export const ENTRY_KINDS = ["job", "study", "project", "course", "volunteer"] as const;
export type EntryKind = (typeof ENTRY_KINDS)[number];

/** They match `Level` in `crates/lg-core/src/profile.rs`. */
export const LEVELS = ["A1", "A2", "B1", "B2", "C1", "C2", "native"] as const;
export type Level = (typeof LEVELS)[number];

/** They match `Detail` in `crates/lg-core/src/dossier.rs`. */
export const DETAILS = ["name", "email", "phone", "place", "country", "link"] as const;
export type Detail = (typeof DETAILS)[number];

const language = oneOf(...LANGUAGES);
const level = oneOf(...LEVELS);
/** A year, a month or a day. The core checks that it exists. */
const date = text(/^\d{4}(?:-\d{2}(?:-\d{2})?)?$/u, "a date");
/** `null` means that nobody knows it, and `current` that it has not ended. */
const end = nullable(text(/^(?:current|\d{4}(?:-\d{2}(?:-\d{2})?)?)$/u, "a date or current"));
/** Reads `Words` in `crates/lg-core/src/language.rs`. */
export const words = object({ es: optional(string), en: optional(string) });
const state = oneOf("draft", "confirmed");
const origin = variant("from", {
  typed: object({ from: oneOf("typed") }),
  file: object({ from: oneOf("file"), name: string, words: string }),
  proposal: object({ from: oneOf("proposal") }),
});

const ofFact = { id: string, words, starred: boolean, state, origin };
const fact = variant("kind", {
  statement: object({ kind: oneOf("statement"), ...ofFact }),
  skill: object({ kind: oneOf("skill"), ...ofFact }),
  license: object({ kind: oneOf("license"), ...ofFact }),
  language: object({ kind: oneOf("language"), language: string, level: nullable(level), ...ofFact }),
  certificate: object({ kind: oneOf("certificate"), organization: string, date: nullable(date), ...ofFact }),
});

const entry = object({
  id: string,
  kind: oneOf(...ENTRY_KINDS),
  organization: string,
  role: words,
  place: string,
  start: nullable(date),
  end,
  facts: array(fact),
  state,
  origin,
});

const introduction = object({ id: string, direction: string, words, state, origin });
const link = object({ label: string, url: string });

const profile = object({
  id: string,
  person: object({
    name: string,
    email: string,
    phone: string,
    place: string,
    country: string,
    links: array(link),
  }),
  languages: array(language),
  introductions: array(introduction),
  entries: array(entry),
  facts: array(fact),
});

const difference = variant("field", {
  dates: object({ field: oneOf("dates"), start: nullable(date), end }),
  place: object({ field: oneOf("place"), text: string }),
  role: object({ field: oneOf("role"), language, text: string }),
  level: object({ field: oneOf("level"), level }),
  certificate: object({ field: oneOf("certificate"), organization: string, date: nullable(date) }),
  words: object({ field: oneOf("words"), language, text: string }),
});

const ofMatter = { id: string, lines: array(integer) };
const matter = variant("kind", {
  detail: object({ kind: oneOf("detail"), detail: oneOf(...DETAILS), text: string, ...ofMatter }),
  unplaced: object({ kind: oneOf("unplaced"), text: string, ...ofMatter }),
  differs: object({ kind: oneOf("differs"), of: string, difference, ...ofMatter }),
});

const review = object({
  id: string,
  name: string,
  language,
  lines: array(string),
  sources: record(array(integer)),
  unsure_names: array(string),
  open: array(matter),
});

const note = variant("says", {
  no_dates: object({ about: string, says: oneOf("no_dates") }),
  no_start: object({ about: string, says: oneOf("no_start") }),
  no_end: object({ about: string, says: oneOf("no_end") }),
  reversed: object({ about: string, says: oneOf("reversed") }),
  no_words: object({ about: string, says: oneOf("no_words"), language, of: array(string) }),
  looks_like: object({ about: string, says: oneOf("looks_like"), other: string }),
});

/** Reads the profile as `ProfileView` in `crates/lg-app/src/profile.rs` writes it. */
export const profileView = object({
  dossier: object({ profile, reviews: array(review) }),
  order: array(string),
  notes: array(note),
  can_undo: boolean,
  can_redo: boolean,
});

/** Reads `Received` in `crates/lg-app/src/profile.rs`. The review is `null` when the profile already had everything. */
export const received = object({ view: profileView, review: nullable(string) });

export type ProfileView = Infer<typeof profileView>;
export type Received = Infer<typeof received>;
export type Profile = Infer<typeof profile>;
export type Entry = Infer<typeof entry>;
export type Fact = Infer<typeof fact>;
export type Introduction = Infer<typeof introduction>;
export type Link = Infer<typeof link>;
export type Words = Infer<typeof words>;
export type Review = Infer<typeof review>;
export type Matter = Infer<typeof matter>;
export type Difference = Infer<typeof difference>;
export type Note = Infer<typeof note>;
export type End = Infer<typeof end>;

/** What a fact says, without its words. It matches `FactKind` in `crates/lg-core/src/profile.rs`. */
export type FactKind =
  | { readonly kind: "statement" | "skill" | "license" }
  | { readonly kind: "language"; readonly language: string; readonly level: Level | null }
  | { readonly kind: "certificate"; readonly organization: string; readonly date: string | null };

/** One change that the person asks for. It matches `Change` in `crates/lg-core/src/change.rs`. */
export type Change =
  | { readonly change: "write_detail"; readonly detail: Detail; readonly text: string }
  | { readonly change: "links"; readonly links: readonly Link[] }
  | { readonly change: "languages"; readonly languages: readonly Language[] }
  | {
      readonly change: "add_introduction";
      readonly id: string;
      readonly direction: string;
      readonly language: Language;
      readonly text: string;
    }
  | { readonly change: "write_direction"; readonly id: string; readonly direction: string }
  | { readonly change: "add_entry"; readonly id: string; readonly kind: EntryKind; readonly at: number }
  | { readonly change: "write_organization" | "write_place"; readonly id: string; readonly text: string }
  | {
      readonly change: "write_role" | "write_words";
      readonly id: string;
      readonly language: Language;
      readonly text: string;
    }
  | { readonly change: "write_dates"; readonly id: string; readonly start: string | null; readonly end: End }
  | { readonly change: "entry_kind"; readonly id: string; readonly kind: EntryKind }
  | {
      readonly change: "add_fact";
      readonly id: string;
      readonly entry: string | null;
      readonly fact: FactKind;
      readonly language: Language;
      readonly text: string;
      readonly at: number;
    }
  | { readonly change: "fact_kind"; readonly id: string; readonly fact: FactKind }
  | { readonly change: "join"; readonly id: string; readonly other: string }
  | { readonly change: "star"; readonly id: string; readonly starred: boolean }
  | {
      readonly change: "move_fact";
      readonly id: string;
      readonly entry: string | null;
      readonly at: number;
    }
  | { readonly change: "move_entry"; readonly id: string; readonly at: number }
  | { readonly change: "remove" | "confirm"; readonly ids: readonly string[] }
  | { readonly change: "swap_names"; readonly entries: readonly string[] }
  | { readonly change: "accept"; readonly review: string; readonly matter: string }
  | {
      readonly change: "place";
      readonly review: string;
      readonly matter: string;
      readonly id: string;
      readonly entry: string | null;
      readonly fact: FactKind;
    }
  | { readonly change: "dismiss"; readonly review: string; readonly matters: readonly string[] }
  | { readonly change: "end_review"; readonly review: string };
