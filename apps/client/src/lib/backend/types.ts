import { LANGUAGES, type Language } from "./profile";
import { boolean, integer, nullable, object, oneOf, type Infer } from "./schema";

/** They match `Theme` in `crates/lg-store/src/settings.rs`. */
export const THEMES = ["system", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

/** How the documents look. They match `Design` in `crates/lg-core/src/design.rs`. */
export const DESIGNS = ["sans", "serif", "mixed"] as const;
export type Design = (typeof DESIGNS)[number];

/** Sizes of the page of a document. They match `Paper` in `crates/lg-core/src/design.rs`. */
export const PAPERS = ["letter", "a4"] as const;
export type Paper = (typeof PAPERS)[number];

/** Why nothing is kept after the app closes. They match `NotKept` in `crates/lg-app/src/lib.rs`. */
export const NOT_KEPT = ["newer", "damaged", "full", "folder"] as const;
export type NotKept = (typeof NOT_KEPT)[number];

/** One choice of the user. */
export type Setting =
  | { readonly name: "theme"; readonly value: Theme }
  | { readonly name: "language"; readonly value: Language }
  | { readonly name: "design"; readonly value: Design }
  /** Without a paper, it is the usual one of the country of the person. */
  | { readonly name: "paper"; readonly value: Paper | null }
  /** How many days after a sending the app asks again, from 1 to 90. */
  | { readonly name: "interval"; readonly value: number }
  /** Help from a model. It is off until the person wants it. */
  | { readonly name: "help"; readonly value: boolean };

/** Reads the choices as `Preferences` in `crates/lg-app/src/lib.rs` writes them. */
export const preferences = object({
  theme: oneOf(...THEMES),
  language: nullable(oneOf(...LANGUAGES)),
  design: oneOf(...DESIGNS),
  paper: nullable(oneOf(...PAPERS)),
  interval: integer,
  help: boolean,
  not_kept: nullable(oneOf(...NOT_KEPT)),
});

export type Preferences = Infer<typeof preferences>;
