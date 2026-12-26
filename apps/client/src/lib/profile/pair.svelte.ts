import { LANGUAGES, type Fact, type Language, type Profile, type Words } from "$lib/backend";
import type { ProfileStore } from "./store.svelte";

/** The things of the profile that had no text in a language when the person asked for them. */
interface Missing {
  readonly language: Language;
  readonly ids: readonly string[];
}

const isWithout = (language: Language, words: Words): boolean =>
  words[language] === undefined && LANGUAGES.some((one) => words[one] !== undefined);

/** Everything of a profile that has a text, and none in a language. */
function without(language: Language, { introductions, entries, facts }: Profile): string[] {
  const lacks = ({ words }: Pick<Fact, "words">): boolean => isWithout(language, words);
  return [
    ...introductions.filter(lacks),
    ...entries.flatMap((entry) => [
      ...(isWithout(language, entry.role) ? [entry] : []),
      ...entry.facts.filter(lacks),
    ]),
    ...facts.filter(lacks),
  ].map(({ id }) => id);
}

/** The two languages of a profile, side by side. */
export class Pair {
  #wanted = $state(false);
  #missing = $state.raw<Missing>();
  readonly #store: ProfileStore;

  constructor(store: ProfileStore) {
    this.#store = store;
  }

  /** The languages that the person writes the profile in. The page has the first one. */
  get languages(): readonly Language[] {
    return this.#store.view?.dossier.profile.languages ?? [];
  }

  /** The language that the person can add, when there is only one. */
  get spare(): Language | undefined {
    const [first, ...others] = this.languages;
    if (first === undefined || others.length > 0) return undefined;
    return LANGUAGES.find((language) => language !== first);
  }

  get isOpen(): boolean {
    return this.#wanted && this.languages.length > 1;
  }

  open(): void {
    this.#wanted = true;
  }

  close(): void {
    this.#wanted = false;
    this.#missing = undefined;
  }

  /** How many things have no text in a language. */
  count(language: Language): number {
    const profile = this.#store.view?.dossier.profile;
    return profile ? without(language, profile).length : 0;
  }

  /** The confirmed facts and introductions that have no text in a language. */
  lacking(language: Language): readonly string[] {
    const profile = this.#store.view?.dossier.profile;
    if (!profile) return [];
    return [...profile.introductions, ...profile.entries.flatMap(({ facts }) => facts), ...profile.facts]
      .filter(({ state, words }) => state === "confirmed" && isWithout(language, words))
      .map(({ id }) => id);
  }

  /** The language whose missing texts are the only ones on the page. */
  get only(): Language | undefined {
    return this.isOpen ? this.#missing?.language : undefined;
  }

  /** Shows only what has no text in a language, or everything. A line stays while the person writes the text. */
  show(only: Language | undefined): void {
    const profile = this.#store.view?.dossier.profile;
    this.#missing =
      only === undefined || !profile ? undefined : { language: only, ids: without(only, profile) };
  }

  /** Whether a thing is on the page. */
  shows(id: string): boolean {
    return this.only === undefined || this.#missing?.ids.includes(id) === true;
  }

  /** Name of the field of a thing in a language. The second one stands beside the first. */
  field(name: string, language: Language): string {
    return language === this.languages[1] ? `${name}@${language}` : name;
  }
}
