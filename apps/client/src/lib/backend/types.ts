import { boolean, nullable, object, oneOf, type Infer } from "./schema";

/** Languages of the interface. They match `Language` in `crates/lg-core/src/language.rs`. */
export const LANGUAGES = ["es", "en"] as const;
export type Language = (typeof LANGUAGES)[number];

/** They match `Theme` in `crates/lg-store/src/settings.rs`. */
export const THEMES = ["system", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

/** One choice of the user. */
export type Setting =
  { readonly name: "theme"; readonly value: Theme } | { readonly name: "language"; readonly value: Language };

/** How the interface reads the answer of each command. */
export const ANSWERS = {
  preferences: object({
    theme: oneOf(...THEMES),
    language: nullable(oneOf(...LANGUAGES)),
    kept: boolean,
  }),
} as const;

export type Preferences = Infer<typeof ANSWERS.preferences>;
