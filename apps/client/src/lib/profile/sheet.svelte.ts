import { tick } from "svelte";
import {
  ENTRY_KINDS,
  LANGUAGES,
  type Change,
  type Entry,
  type EntryKind,
  type Fact,
  type FactKind,
  type Introduction,
  type Language,
  type Note,
  type Profile,
  type Words,
} from "$lib/backend";
import { words } from "$lib/texts/index.svelte";
import { Original } from "./original.svelte";
import { Pair } from "./pair.svelte";
import { placeInAll, step as stepFrom, type Group } from "./places";
import type { Spoken } from "./spoken";
import type { ProfileStore, Wish } from "./store.svelte";

/** A list of lines: the facts of an entry, or one kind of facts of the person. */
export type Place =
  | { readonly entry: string; readonly kind: "statement" }
  | { readonly entry: null; readonly kind: Fact["kind"] | "introduction" };

/** A list whose lines are texts. A language is chosen and not written. */
export type WrittenPlace =
  | Exclude<Place, { readonly entry: null }>
  | {
      readonly entry: null;
      readonly kind: Exclude<Fact["kind"], "language"> | "introduction";
    };

/** A line on the page. One without a thing is new, and the core gets it with its first letter. */
export interface Line<T> {
  readonly id: string;
  readonly thing: T | undefined;
}

/** A new line where the person writes. */
interface Blank {
  readonly id: string;
  readonly place: WrittenPlace;
  /** The line above it, or `null` when it is the first one. */
  readonly after: string | null;
}

/** Things that the person has not confirmed, and where they come from. */
export interface Drafts {
  readonly ids: readonly string[];
  readonly origin: Fact["origin"];
}

/** A text in one of its languages. */
export interface Wording {
  readonly language: Language;
  readonly text: string;
}

const isSame = (one: Place, other: Place): boolean => one.entry === other.entry && one.kind === other.kind;
const idsOf = (things: readonly { readonly id: string }[]): string[] => things.map(({ id }) => id);

/** Name of a note among the notes of the profile. */
export function keyOf(note: Note): string {
  const more = note.says === "no_words" ? note.language : note.says === "looks_like" ? note.other : "";
  return [note.about, note.says, more].join(" ");
}

function factsOf(profile: Profile, { entry, kind }: Place): readonly Fact[] {
  if (entry !== null) return profile.entries.find(({ id }) => id === entry)?.facts ?? [];
  return profile.facts.filter((fact) => fact.kind === kind);
}

/** Whether a field belongs to a thing: it has the name of the thing, or that name and more after a sign. */
const isFieldOf = (name: string | undefined, id: string, sign: "@" | "-"): boolean =>
  name === id || name?.startsWith(id + sign) === true;

/** Whether each of two things has a text in one language, and the second one has the language that is missing. */
function complete(words: Words, others: Words, missing: Language): boolean {
  return LANGUAGES.every((language) =>
    language === missing
      ? words[language] === undefined && others[language] !== undefined
      : words[language] !== undefined && others[language] === undefined,
  );
}

/** What a new line says, before the person writes more about it. */
function newKind(kind: Exclude<WrittenPlace["kind"], "introduction">): FactKind {
  return kind === "certificate" ? { kind, organization: "", date: null } : { kind };
}

/** What the person does on the page of the profile. The store keeps the profile, and this keeps the rest. */
export class Sheet {
  /** The new lines that the core does not have yet, from the oldest to the newest. */
  blanks = $state.raw<readonly Blank[]>([]);
  /** The note whose words are marked. */
  selected = $state<string>();
  /** The entry whose dates are open. */
  dated = $state<string>();
  /** The files that the person reviews. */
  readonly original: Original;
  /** The two languages of the profile, side by side. */
  readonly pair: Pair;
  readonly #store: ProfileStore;
  /** The element of the page, to find its fields. */
  root: HTMLElement | undefined;

  constructor(store: ProfileStore) {
    this.#store = store;
    this.original = new Original(store);
    this.pair = new Pair(store);
  }

  get turn(): number {
    return this.#store.steps.turn;
  }

  /** The language of the page: the first one of the profile, or the one of the interface while it is empty. */
  get language(): Language {
    return this.#store.view?.dossier.profile.languages[0] ?? words.language;
  }

  /** The text of the page, or the one of the other language when it is the only one. */
  wording(from: Words): Wording {
    const { language } = this;
    const other: Language = language === "es" ? "en" : "es";
    const text = from[language] ?? "";
    const spare = from[other] ?? "";
    return text === "" && spare !== "" ? { language: other, text: spare } : { language, text };
  }

  /** The texts of a line: one for each language when they stand side by side. A new line starts with the first. */
  columns(from: Words | undefined): Wording[] {
    if (!from) return [{ language: this.language, text: "" }];
    if (!this.pair.isOpen) return [this.wording(from)];
    return this.pair.languages.map((language) => ({ language, text: from[language] ?? "" }));
  }

  /** The entries of a kind, in the order of a document. */
  entries(kind: EntryKind): Entry[] {
    const view = this.#store.view;
    if (!view) return [];
    const { entries } = view.dossier.profile;
    return view.order
      .flatMap((id) => entries.find((entry) => entry.id === id) ?? [])
      .filter((entry) => entry.kind === kind);
  }

  /** The entries of a kind that are on the page, because they or one of their lines are. */
  shownEntries(kind: EntryKind): Entry[] {
    const { pair } = this;
    return this.entries(kind).filter(({ id, facts }) =>
      idsOf(facts)
        .concat(id)
        .some((one) => pair.shows(one)),
    );
  }

  introductions(): Line<Introduction>[] {
    const place = { entry: null, kind: "introduction" } as const;
    return this.#lines(place, this.#store.view?.dossier.profile.introductions ?? []);
  }

  facts(place: Place): Line<Fact>[] {
    const profile = this.#store.view?.dossier.profile;
    return this.#lines(place, profile ? factsOf(profile, place) : []);
  }

  /** The entries whose two names may be the other way around, from the top of the page to its end. */
  get unsure(): string[] {
    const { unsure } = this.original;
    return idsOf(ENTRY_KINDS.flatMap((kind) => this.entries(kind))).filter((id) => unsure.includes(id));
  }

  /** The notes about some things, in the order of the core. */
  notes(about: readonly string[]): Note[] {
    const { isOpen } = this.pair;
    const found = this.#store.view?.notes.filter((note) => about.includes(note.about)) ?? [];
    // Side by side, the place of the missing text is on the page itself.
    return isOpen ? found.filter(({ says }) => says !== "no_words") : found;
  }

  /** Whether the selected note points to a thing. */
  marks(id: string): boolean {
    const note = this.#store.view?.notes.find((one) => keyOf(one) === this.selected);
    if (note?.says === "looks_like") return note.about === id || note.other === id;
    return note?.says === "no_words" && !this.pair.isOpen && note.of.includes(id);
  }

  /** Asks for a change. The first text decides the language of the profile. */
  ask(wish: Wish, writing?: string): Promise<boolean> {
    const { language } = this;
    return this.#store.change((profile) => {
      const changes = wish(profile);
      const isFirst = profile.languages.length === 0 && changes.some((change) => "language" in change);
      return isFirst ? [{ change: "languages", languages: [language] }, ...changes] : changes;
    }, writing);
  }

  /**
   * Writes a line. The first text of a new line adds it, and an empty one removes the line. Side by side, it removes only
   * the text of that language.
   */
  write(place: Place, id: string, language: Language, text: string, writing: string): Promise<boolean> {
    const blank = this.blanks.find((one) => one.id === id);
    return this.ask((profile) => {
      const group = place.kind === "introduction" ? profile.introductions : factsOf(profile, place);
      const isThere = group.some((thing) => thing.id === id);
      const isGone = text.trim() === "" && !this.pair.isOpen;
      if (isThere && isGone) return [{ change: "remove", ids: [id] }];
      if (isThere) return [{ change: "write_words", id, language, text }];
      if (!blank || text.trim() === "") return [];
      return [this.#addition(profile, blank, language, text)];
    }, writing);
  }

  #addition(profile: Profile, { id, place, after }: Blank, language: Language, text: string): Change {
    if (place.kind === "introduction") {
      return { change: "add_introduction", id, direction: "", language, text };
    }
    const { entry, kind } = place;
    const group = idsOf(factsOf(profile, place));
    const all = entry === null ? idsOf(profile.facts) : group;
    const to = after === null ? 0 : group.includes(after) ? group.indexOf(after) + 1 : group.length;
    return {
      change: "add_fact",
      id,
      entry,
      fact: newKind(kind),
      language,
      text,
      at: placeInAll(all, group, to),
    };
  }

  /** Opens a new line below another one, or at the end. A line without text gets none below it. */
  async add(place: WrittenPlace, after?: string): Promise<void> {
    const lines = place.kind === "introduction" ? this.introductions() : this.facts(place);
    const above = after ?? lines.at(-1)?.id ?? null;
    const written = this.#inks().filter(
      ({ dataset }) => above !== null && isFieldOf(dataset["ink"], above, "@"),
    );
    if (above !== null && written.length > 0 && written.every(({ value }) => value.trim() === "")) {
      return this.focus(above);
    }
    const id = crypto.randomUUID();
    // It does not wait for the core, because the next letters are already on their way.
    this.blanks = [...this.blanks, { id, place, after: above }];
    await this.focus(id);
  }

  /** The person left a new line. An empty one disappears, and one with text is not new when the core has it. */
  async leave(id: string, text: string): Promise<void> {
    if (!this.blanks.some((blank) => blank.id === id)) return;
    if (text.trim() !== "") {
      await this.#store.steps.rest();
      const profile = this.#store.view?.dossier.profile;
      const all = [...(profile?.introductions ?? []), ...(profile?.facts ?? [])];
      const inEntries = profile?.entries.flatMap(({ facts }) => facts) ?? [];
      if (![...all, ...inEntries].some((thing) => thing.id === id)) return;
    }
    this.blanks = this.blanks.filter((blank) => blank.id !== id);
  }

  async addEntry(kind: EntryKind): Promise<void> {
    const id = crypto.randomUUID();
    const isDone = await this.ask(({ entries }) => [{ change: "add_entry", id, kind, at: entries.length }]);
    if (isDone) await this.focus(`${id}-role`);
  }

  /**
   * Writes the role of an entry. An empty text removes it in every language, so the other one does not appear. Side by
   * side, it removes only the text of that language.
   */
  writeRole(id: string, language: Language, text: string, writing: string): Promise<boolean> {
    return this.ask(({ entries }) => {
      const role = entries.find((entry) => entry.id === id)?.role;
      const isGone = text.trim() === "" && !this.pair.isOpen;
      const of = isGone ? LANGUAGES.filter((one) => role?.[one] !== undefined) : [language];
      return of.map((one) => ({ change: "write_role", id, language: one, text }));
    }, writing);
  }

  /** Writes one or both dates of an entry. Each date is a step of its own for undo. */
  writeDates(id: string, dates: Partial<Pick<Entry, "start" | "end">>): Promise<boolean> {
    return this.ask(
      ({ entries }) => {
        const entry = entries.find((one) => one.id === id);
        return entry ? [{ change: "write_dates", id, start: entry.start, end: entry.end, ...dates }] : [];
      },
      `${id}-${Object.keys(dates).join("-")}`,
    );
  }

  /** Adds a language that the person speaks, with its name in both languages of the documents. */
  addSpoken({ code, ...names }: Spoken): Promise<boolean> {
    const id = crypto.randomUUID();
    const { language } = this;
    return this.ask(({ facts }) => [
      {
        change: "add_fact",
        id,
        entry: null,
        fact: { kind: "language", language: code, level: null },
        language,
        text: names[language],
        at: facts.length,
      },
      ...LANGUAGES.filter((one) => one !== language).map(
        (one) => ({ change: "write_words", id, language: one, text: names[one] }) as const,
      ),
    ]);
  }

  async remove(id: string): Promise<void> {
    const at = this.#inks().findIndex(
      ({ dataset }) => isFieldOf(dataset["ink"], id, "@") || isFieldOf(dataset["ink"], id, "-"),
    );
    if (!(await this.ask(() => [{ change: "remove", ids: [id] }]))) return;
    await tick();
    const left = this.#inks();
    (left[Math.min(at, left.length - 1)] ?? this.root)?.focus();
  }

  /** Everything that the app read from a file and that the person has not confirmed. */
  get drafts(): string[] {
    const profile = this.#store.view?.dossier.profile;
    if (!profile) return [];
    const inEntries = profile.entries.flatMap((entry): readonly (Entry | Fact)[] =>
      entry.state === "draft" ? [entry] : entry.facts,
    );
    return idsOf(
      [...profile.introductions, ...inEntries, ...profile.facts].filter(({ state }) => state === "draft"),
    );
  }

  async confirmDrafts(ids: readonly string[]): Promise<void> {
    await this.ask(() => [{ change: "confirm", ids }]);
    await this.keepFocus();
  }

  /** Gives the focus to the page when the button of an action is gone. */
  async keepFocus(): Promise<void> {
    await tick();
    if (document.activeElement === document.body) this.root?.focus({ preventScroll: true });
  }

  star(id: string, starred: boolean): Promise<boolean> {
    return this.ask(() => [{ change: "star", id, starred }]);
  }

  /** Puts a line at a position of a list. Positions count without the line. */
  put(id: string, place: Place, to: number): Promise<boolean> {
    return this.ask((profile) => [this.#movement(profile, id, place, to)]);
  }

  /** Moves a line one step, also from one job to the next. The line keeps the focus. */
  async move(place: Place, id: string, by: -1 | 1): Promise<void> {
    if (place.kind === "introduction") return;
    const mine = this.#inks().filter(({ dataset }) => isFieldOf(dataset["ink"], id, "@"));
    const field = mine.find((ink) => ink === document.activeElement) ?? mine[0];
    const caret = field?.selectionStart ?? 0;
    const hadFocus = field === document.activeElement;
    const isDone = await this.ask((profile) => {
      const target = stepFrom(this.#groups(profile, place), id, by);
      if (!target) return [];
      const next: Place = target.entry === null ? place : { entry: target.entry, kind: "statement" };
      return [this.#movement(profile, id, next, target.to)];
    });
    if (!isDone || (!hadFocus && document.activeElement !== document.body)) return;
    await this.focus(field?.dataset["ink"] ?? id, caret);
  }

  #movement(profile: Profile, id: string, place: Place, to: number): Change {
    const group = idsOf(factsOf(profile, place));
    const all = place.entry === null ? idsOf(profile.facts) : group;
    return { change: "move_fact", id, entry: place.entry, at: placeInAll(all, group, to, id) };
  }

  /** The lists that a line can go through with the keyboard, from the top of the page to its end. */
  #groups(profile: Profile, place: Place): Group[] {
    if (place.entry === null) return [{ entry: null, ids: idsOf(factsOf(profile, place)) }];
    return ENTRY_KINDS.flatMap((kind) => this.entries(kind)).map(({ id, facts }) => ({
      entry: id,
      ids: idsOf(facts),
    }));
  }

  #lines<T extends { readonly id: string }>(place: Place, things: readonly T[]): Line<T>[] {
    const lines: Line<T>[] = things.map((thing) => ({ id: thing.id, thing }));
    for (const blank of this.blanks) {
      if (!isSame(blank.place, place) || lines.some(({ id }) => id === blank.id)) continue;
      const above = lines.findIndex(({ id }) => id === blank.after);
      const at = blank.after === null ? 0 : above === -1 ? lines.length : above + 1;
      lines.splice(at, 0, { id: blank.id, thing: undefined });
    }
    return lines;
  }

  #inks(): HTMLTextAreaElement[] {
    return [...(this.root?.querySelectorAll<HTMLTextAreaElement>("[data-ink]") ?? [])];
  }

  #ink(name: string): HTMLTextAreaElement | undefined {
    return this.#inks().find((ink) => ink.dataset["ink"] === name);
  }

  /** Gives the focus to a field, with the caret at its end or at a letter. */
  async focus(name: string, caret?: number): Promise<void> {
    await tick();
    const field = this.#ink(name);
    field?.focus();
    const at = caret ?? field?.value.length ?? 0;
    field?.setSelectionRange(at, at);
  }

  /** Sets the languages that the person writes the profile in. The page has the first one. */
  setLanguages(languages: readonly Language[]): Promise<boolean> {
    return this.ask(() => [{ change: "languages", languages }]);
  }

  /** Goes to the place of a text that is missing in a language, with the two languages side by side. */
  async writeMissing(id: string, language: Language): Promise<void> {
    this.pair.open();
    await tick();
    const isRole = this.#ink(`${id}-role`) !== undefined;
    await this.focus(this.pair.field(isRole ? `${id}-role` : id, language));
  }

  /** The things of the same list that say in one language what a line does not say yet, and only in that one. */
  matches(place: Place, id: string, language: Language): (Fact | Introduction)[] {
    const profile = this.#store.view?.dossier.profile;
    if (!profile || place.kind === "language") return [];
    const group = place.kind === "introduction" ? profile.introductions : factsOf(profile, place);
    const words = group.find((thing) => thing.id === id)?.words;
    if (!words) return [];
    return group.filter((thing) => thing.id !== id && complete(words, thing.words, language));
  }

  /** The entries that can be the same one, written in the other language. */
  twins({ id, kind, role }: Entry): Entry[] {
    const [missing] = LANGUAGES.filter((language) => role[language] === undefined);
    if (missing === undefined) return [];
    return this.entries(kind).filter((entry) => entry.id !== id && complete(role, entry.role, missing));
  }

  /** Makes one thing of two that say the same in two languages. The first one keeps its place. */
  async join(id: string, other: string, field: string): Promise<void> {
    if (await this.ask(() => [{ change: "join", id, other }])) await this.focus(field);
  }

  /** Goes to the first of some things on the page. */
  async focusFirst(ids: readonly string[]): Promise<void> {
    const isOne = (name: string): boolean => ids.some((id) => name === id || name === `${id}-role`);
    const names = this.#inks().map(({ dataset }) => dataset["ink"] ?? "");
    const first = names.find(isOne);
    if (first !== undefined) return this.focus(first);
    // A language is chosen and not written, so it has no field.
    const [thing] = ids;
    if (thing !== undefined) this.original.visit(thing);
  }

  /** Brings a question of a file into view. */
  showQuestion(key: string, within: HTMLElement | undefined): void {
    const all = [...(within?.querySelectorAll<HTMLElement>("[data-question]") ?? [])];
    const note = all.find(({ dataset }) => dataset["question"] === key);
    note?.querySelector("button")?.focus();
  }

  /** Goes from the field with the focus to the one before or after it. From the second language it stays in it. */
  go(by: -1 | 1): boolean {
    const isSecond = (ink: Element | null): boolean =>
      ink instanceof HTMLElement && ink.dataset["ink"]?.includes("@") === true;
    const column = isSecond(document.activeElement);
    const inks = this.#inks().filter((ink) => isSecond(ink) === column);
    const next = inks[inks.findIndex((ink) => ink === document.activeElement) + by];
    if (!next) return false;
    next.focus();
    const at = by === -1 ? next.value.length : 0;
    next.setSelectionRange(at, at);
    return true;
  }
}
