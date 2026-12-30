import { LANGUAGES, type EntryKind, type FactKind, type Matter, type Review } from "$lib/backend";
import type { ProfileStore } from "./store.svelte";

/** A question of a file that waits for the person. */
export interface Open<M extends Matter = Matter> {
  /** Name among the questions of all files. */
  readonly key: string;
  readonly review: string;
  readonly matter: M;
}

type Detail = Extract<Matter, { readonly kind: "detail" }>;
type Unplaced = Extract<Matter, { readonly kind: "unplaced" }>;
type Differs = Extract<Matter, { readonly kind: "differs" }>;

/** Where the person is: at something of the profile, or at a question of a file. */
type Spot = { readonly is: "thing"; readonly id: string } | { readonly is: "question"; readonly key: string };

/** A choice that counts until another file comes in. */
interface Choice {
  readonly newest: string;
  readonly review: string;
}

/** The place of a text in the profile. */
export interface Target {
  /** The job or study, or `null` when the fact belongs to the person. */
  readonly entry: string | null;
  readonly fact: FactKind;
}

const openOf = ({ id, open }: Review): Open[] =>
  open.map((matter) => ({ key: `${id} ${matter.id}`, review: id, matter }));

/** The files that the person reviews, beside the profile. */
export class Original {
  #spot = $state.raw<Spot>();
  #chosen = $state.raw<Choice>();
  /** The newest file when the person hid the files. */
  #hidden = $state<string>();
  readonly #store: ProfileStore;

  constructor(store: ProfileStore) {
    this.#store = store;
  }

  /** The files under review, the newest last. */
  get reviews(): readonly Review[] {
    return this.#store.view?.dossier.reviews ?? [];
  }

  get #newest(): string | undefined {
    return this.reviews.at(-1)?.id;
  }

  /** The file on the screen. */
  get shown(): Review | undefined {
    const choice = this.#chosen?.newest === this.#newest ? this.#chosen?.review : undefined;
    return this.reviews.find(({ id }) => id === choice) ?? this.reviews.at(-1);
  }

  /** Whether the file is beside the profile. A new file always is. */
  get isOpen(): boolean {
    return this.#newest !== undefined && this.#hidden !== this.#newest;
  }

  toggle(): void {
    this.#hidden = this.isOpen ? this.#newest : undefined;
  }

  choose(review: string): void {
    const newest = this.#newest;
    if (newest !== undefined) this.#chosen = { newest, review };
  }

  /** The lines of the file that say what the person looks at. */
  get marks(): readonly number[] {
    const { shown } = this;
    const spot = this.#spot;
    if (!shown || !spot) return [];
    if (spot.is === "thing") return shown.sources[spot.id] ?? [];
    return openOf(shown).find(({ key }) => key === spot.key)?.matter.lines ?? [];
  }

  /** The person is at a line, a job or a study of the profile. The page shows the file that it comes from. */
  visit(id: string): void {
    this.#spot = { is: "thing", id };
    if (this.shown?.sources[id]) return;
    const from = this.reviews.findLast(({ sources }) => sources[id] !== undefined);
    if (from) this.choose(from.id);
  }

  /** Whether the person looks at a question. */
  isAt(key: string): boolean {
    return this.#spot?.is === "question" && this.#spot.key === key;
  }

  ask({ key, review }: Open): void {
    this.#spot = { is: "question", key };
    this.choose(review);
  }

  /** The question that a line of the file belongs to. */
  questionAt(line: number): Open | undefined {
    return this.shown && openOf(this.shown).find(({ matter }) => matter.lines.includes(line));
  }

  /** What the profile has from a line of the file, only the things that come from the fewest lines. */
  thingsAt(line: number): string[] {
    const found = Object.entries(this.shown?.sources ?? {}).filter(([, lines]) => lines.includes(line));
    const fewest = Math.min(...found.map(([, lines]) => lines.length));
    return found.filter(([, lines]) => lines.length === fewest).map(([id]) => id);
  }

  /** The contact details that a file says. */
  get details(): Open<Detail>[] {
    return this.reviews.flatMap(openOf).flatMap(({ matter, ...open }) => {
      return matter.kind === "detail" ? [{ ...open, matter }] : [];
    });
  }

  /** What the files say about some things of the profile, when the profile says something else. */
  differences(about: readonly string[]): Open<Differs>[] {
    return this.reviews.flatMap(openOf).flatMap(({ matter, ...open }) => {
      return matter.kind === "differs" && about.includes(matter.of) ? [{ ...open, matter }] : [];
    });
  }

  /** The texts of the file on the screen that have no place yet. */
  get unplaced(): Open<Unplaced>[] {
    return (this.shown ? openOf(this.shown) : []).flatMap(({ matter, ...open }) => {
      return matter.kind === "unplaced" ? [{ ...open, matter }] : [];
    });
  }

  /** The entries whose position and organization may be the other way around. */
  get unsure(): string[] {
    const entries = this.#store.view?.dossier.profile.entries ?? [];
    const isUnsure = (id: string): boolean =>
      this.reviews.some(({ unsure_names }) => unsure_names.includes(id));
    return entries.map(({ id }) => id).filter((id) => isUnsure(id) && this.canSwap(id));
  }

  /** Whether an entry has both an organization and a position. */
  hasTwoNames(id: string): boolean {
    const entry = this.#store.view?.dossier.profile.entries.find((one) => one.id === id);
    if (!entry) return false;
    return entry.organization !== "" && LANGUAGES.some((language) => entry.role[language] !== undefined);
  }

  /** An organization has one name, so a position in two languages cannot take its place. */
  canSwap(id: string): boolean {
    const role = this.#store.view?.dossier.profile.entries.find((entry) => entry.id === id)?.role;
    return role !== undefined && LANGUAGES.filter((language) => role[language] !== undefined).length < 2;
  }

  swap(entries: readonly string[]): Promise<boolean> {
    return this.#store.change(() => [{ change: "swap_names", entries }]);
  }

  setKind(id: string, kind: EntryKind): Promise<boolean> {
    return this.#store.change(() => [{ change: "entry_kind", id, kind }]);
  }

  /** Writes in the profile what the file says. */
  use({ review, matter }: Open): Promise<boolean> {
    return this.#store.change(() => [{ change: "accept", review, matter: matter.id }]);
  }

  /** Leaves the profile as it is. */
  leave(questions: readonly Open[]): Promise<boolean> {
    return this.#store.change(() =>
      questions.map(({ review, matter }) => ({ change: "dismiss", review, matters: [matter.id] })),
    );
  }

  /** Makes a fact of a text, and gives its name. */
  async place({ review, matter }: Open<Unplaced>, { entry, fact }: Target): Promise<string | undefined> {
    const id = crypto.randomUUID();
    const isDone = await this.#store.change(() => [
      { change: "place", review, matter: matter.id, id, entry, fact },
    ]);
    return isDone ? id : undefined;
  }

  /** The person has finished with a file. What is still a draft stays one. */
  end(review: string): Promise<boolean> {
    return this.#store.change(() => [{ change: "end_review", review }]);
  }
}
