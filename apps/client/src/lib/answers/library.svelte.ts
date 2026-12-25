import { steps as shared, Steps } from "$lib/app/steps.svelte";
import type { Backend, LibraryChange, LibraryView } from "$lib/backend";
import { words } from "$lib/texts/index.svelte";

/** The saved answers on the screen. The core owns them, and this has its last answer. */
export class LibraryStore {
  view = $state.raw<LibraryView>();
  /** The last read did not come. */
  isUnread = $state(false);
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
