import { steps as shared, Steps } from "$lib/app/steps.svelte";
import type { Backend, KeptPlace, LibraryChange, LibraryView } from "$lib/backend";
import { words } from "$lib/texts/index.svelte";

/** The saved answers on the screen. The core owns them, and this has its last answer. */
export class LibraryStore {
  view = $state.raw<LibraryView>();
  /** The last read did not come. */
  isUnread = $state(false);
  /** A new paragraph for letters, until the person saves it. It stays when they look at another page. */
  draft = $state.raw<{ readonly place: KeptPlace; readonly text: string }>();
  readonly steps: Steps;
  #backend: Backend | undefined;

  constructor(steps = new Steps()) {
    this.steps = steps;
    // The offers also depend on the profile, for example on the country where the person lives.
    steps.follow(async ({ job, library }) => {
      if (this.view && (library || job === null)) await this.#read();
    });
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  async load(): Promise<void> {
    this.isUnread = !(await this.steps.read(() => this.#read()));
  }

  /** Changes a saved answer or a paragraph for letters, as in {@link Steps.change}. */
  change(change: LibraryChange, writing?: string): Promise<boolean> {
    return this.steps.change(
      async () => (this.view = await this.#core.changeLibrary(change, words.language, writing)),
      writing,
    );
  }

  /** Changes one saved answer. When it cannot be stored, the newest answer waits for its turn as every text does. */
  answer(change: Extract<LibraryChange, { change: "add" | "write" | "remove" }>): Promise<boolean> {
    const about = change.change === "add" ? change.key : change.id;
    return this.steps.change(
      async () => (this.view = await this.#core.changeLibrary(change, words.language)),
      `answer ${about}`,
    );
  }

  /** Saves the new paragraph. It stays as a draft until it is stored. */
  async saveDraft(): Promise<void> {
    if (!this.draft || this.draft.text.trim() === "") return;
    const { place, text } = this.draft;
    const mine = this.draft;
    if (await this.change({ change: "add_paragraph", place, language: words.language, text }))
      if (this.draft === mine) this.draft = undefined;
  }

  /** Gives whether the person left no paragraph without saving it. */
  rest(): Promise<boolean> {
    return Promise.resolve(!this.draft || this.draft.text.trim() === "");
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }

  async #read(): Promise<LibraryView> {
    this.view = await this.#core.library(words.language);
    return this.view;
  }
}

export const library = new LibraryStore(shared);
