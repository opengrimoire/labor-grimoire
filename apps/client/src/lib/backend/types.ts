import { LANGUAGES, type Language } from "./profile";
import { nullable, object, oneOf, type Infer } from "./schema";

/** They match `Theme` in `crates/lg-store/src/settings.rs`. */
export const THEMES = ["system", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

/** Why nothing is kept after the app closes. They match `NotKept` in `crates/lg-app/src/lib.rs`. */
export const NOT_KEPT = ["newer", "damaged", "full", "folder"] as const;
export type NotKept = (typeof NOT_KEPT)[number];

/** One choice of the user. */
export type Setting =
  { readonly name: "theme"; readonly value: Theme } | { readonly name: "language"; readonly value: Language };

/** Reads the choices as `Preferences` in `crates/lg-app/src/lib.rs` writes them. */
export const preferences = object({
  theme: oneOf(...THEMES),
  language: nullable(oneOf(...LANGUAGES)),
  not_kept: nullable(oneOf(...NOT_KEPT)),
});

export type Preferences = Infer<typeof preferences>;
