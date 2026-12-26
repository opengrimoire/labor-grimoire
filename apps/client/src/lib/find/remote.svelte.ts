import {
  CoreError,
  type Backend,
  type LinkedJob,
  type LinkProblem,
  type RemoteRow,
  type RemoteSearch,
} from "$lib/backend";

/** Why a search has no answer. */
export type SearchProblem = LinkProblem | { readonly why: "failed" };

/** Where a search is. This store is the one owner of it. */
export type Searching =
  | { readonly is: "nothing" }
  | { readonly is: "asking" }
  | { readonly is: "answered"; readonly isLast: boolean }
  | { readonly is: "refused"; readonly problem: SearchProblem };

/** The search in the open board. The site is asked only when the person wants it. */
export class RemoteStore {
  words = $state("");
  /** Without a choice, it is the country where the person lives. */
  chosen = $state<string | null>();
  jobs = $state.raw<readonly RemoteRow[]>([]);
  now = $state.raw<Searching>({ is: "nothing" });
  /** What the shown jobs are an answer to. */
  asked = $state.raw<RemoteSearch>();
  readonly #home: () => string | null;
  #backend: Backend | undefined;

  /** @param home - Gives the code of the country where the person lives, if they say it. */
  constructor(home: () => string | null) {
    this.#home = home;
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  get country(): string | null {
    return this.chosen === undefined ? this.#home() : this.chosen;
  }

  /** Asks for the newest jobs with these words. */
  async search(): Promise<void> {
    if (this.now.is === "asking") return;
    this.jobs = [];
    await this.#ask({ words: this.words, country: this.country, page: 1 });
  }

  /** Asks for the next part, or again for the one that did not come. */
  async more(): Promise<void> {
    const { asked } = this;
    if (this.now.is === "asking" || !asked) return;
    await this.#ask(this.now.is === "refused" ? asked : { ...asked, page: asked.page + 1 });
  }

  /** Reads one job from its site. */
  read({ address }: RemoteRow): Promise<LinkedJob> {
    return this.#core.readLink(address);
  }

  async #ask(search: RemoteSearch): Promise<void> {
    this.asked = search;
    this.now = { is: "asking" };
    try {
      const { jobs, is_last } = await this.#core.searchRemote(search);
      // A job that came to the site meanwhile moves the others to the next part.
      const there = this.jobs.map(({ address }) => address);
      this.jobs = [...this.jobs, ...jobs.filter(({ address }) => !there.includes(address))];
      this.now = { is: "answered", isLast: is_last };
    } catch (error) {
      if (error instanceof CoreError && error.problem.kind === "link") {
        this.now = { is: "refused", problem: error.problem.detail };
      } else {
        console.error(error);
        this.now = { is: "refused", problem: { why: "failed" } };
      }
    }
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }
}
