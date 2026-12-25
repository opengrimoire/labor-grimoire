import type { CvView } from "$lib/backend";
import { answeredBy, answersIn, linesFor, onPage, type Answers } from "./answers";

/** What the person selected: a requirement of the posting or a line of the CV. */
export interface Picked {
  readonly kind: "requirement" | "line";
  readonly id: string;
}

const one = (id: string): ReadonlySet<string> => new Set([id]);
const NONE: ReadonlySet<string> = new Set();

/** The links between the posting and the CV, which are the same in both directions. */
export class Links {
  picked = $state.raw<Picked>();
  readonly #view: () => CvView | undefined;

  constructor(view: () => CvView | undefined) {
    this.#view = view;
  }

  readonly #answers = $derived.by(() => {
    const view = this.#view();
    return view && answersIn(view);
  });

  /** The requirements that are marked now. */
  readonly requirements = $derived.by((): ReadonlySet<string> => {
    const [picked, view] = [this.picked, this.#view()];
    if (!picked) return NONE;
    if (picked.kind === "requirement") return one(picked.id);
    return view ? answeredBy(view, picked.id) : NONE;
  });

  /** The lines of the CV that are marked now. */
  readonly lines = $derived.by((): ReadonlySet<string> => {
    const [picked, view] = [this.picked, this.#view()];
    if (!picked) return NONE;
    if (picked.kind === "line") return one(picked.id);
    return view ? linesFor(view, this.answersOf(picked.id)) : NONE;
  });

  readonly #onPage = $derived.by(() => {
    const view = this.#view();
    return view ? onPage(view) : NONE;
  });

  /** Whether something of the profile is on this CV. */
  isOnPage(id: string): boolean {
    return this.#onPage.has(id);
  }

  /** What answers a requirement, or nothing while the CV is not there or the requirement does not count. */
  answersOf(requirement: string): Answers | undefined {
    return this.#answers?.get(requirement);
  }

  isPicked(kind: Picked["kind"], id: string): boolean {
    return this.picked?.kind === kind && this.picked.id === id;
  }

  pick(kind: Picked["kind"], id: string): void {
    this.picked = { kind, id };
  }

  /** Selects something, or nothing when it was selected. */
  toggle(kind: Picked["kind"], id: string): void {
    if (this.isPicked(kind, id)) this.clear();
    else this.pick(kind, id);
  }

  clear(): void {
    this.picked = undefined;
  }
}
