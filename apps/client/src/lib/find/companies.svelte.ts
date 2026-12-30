import {
  CoreError,
  type Backend,
  type CompanyOffer,
  type CompanyRow,
  type FindView,
  type JobFilter,
  type LinkedJob,
  type LocalCompanies,
  type OpeningRow,
} from "$lib/backend";
import { steps as shared, type Steps } from "$lib/app/steps.svelte";

/** Jobs that the page has at first, and how many more each time. */
const MOST = 200;
/** The same for the companies of a country. */
const MOST_LOCAL = 40;

/** What the person chose. Without a country of their own, it is the one where they live. */
export type Chosen = Omit<JobFilter, "most" | "country"> & { readonly country?: string | null };

const NOTHING: Chosen = { words: "", with_unknown: false, is_remote: false, language: null, board: null };

/** The companies that the person follows, with their open jobs. */
export class CompanyStore {
  view = $state.raw<FindView>();
  /** The last read did not come. */
  isUnread = $state(false);
  chosen = $state.raw<Chosen>(NOTHING);
  /** Companies whose site did not answer yet. */
  reading = $state.raw<readonly string[]>([]);
  /** The person follows as many companies as the app can check. */
  isFull = $state(false);
  /** Companies with the typed words in their name. */
  offers = $state.raw<readonly CompanyOffer[]>([]);
  /** No company has the typed words, and they are no link that the app can follow. */
  hasNoOffers = $state(false);
  /** The companies with jobs in the country of the person, when they want to see them. */
  local = $state.raw<LocalCompanies>();
  readonly steps: Steps;
  readonly #home: () => string | null;
  #most = MOST;
  #backend: Backend | undefined;
  /** The number of the last question of each kind. An older answer comes too late. */
  #asked = 0;
  #searched = 0;

  /** @param home - Gives the code of the country where the person lives, if they say it. */
  constructor(steps: Steps, home: () => string | null) {
    this.steps = steps;
    this.#home = home;
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** The country where the person lives, if they say it. */
  get home(): string | null {
    return this.#home();
  }

  /** The country of the filter. */
  get country(): string | null {
    return this.chosen.country === undefined ? this.#home() : this.chosen.country;
  }

  /** Whether the filter hides something. */
  get isFiltered(): boolean {
    const { words, is_remote, language, board } = this.chosen;
    return words.trim() !== "" || is_remote || language !== null || board !== null || this.country !== null;
  }

  /** Reads the companies and the jobs that fit the filter. */
  async load(): Promise<void> {
    this.#asked += 1;
    const asked = this.#asked;
    try {
      const view = await this.#core.find({ ...this.chosen, country: this.country, most: this.#most });
      if (asked !== this.#asked) return;
      // Undo can take away the company of the filter.
      const { board } = this.chosen;
      if (board !== null && !view.companies.some((company) => company.board === board)) {
        await this.choose({ board: null });
        return;
      }
      this.view = view;
      this.isUnread = false;
    } catch (error) {
      if (asked !== this.#asked) return;
      console.error(error);
      this.isUnread = true;
    }
  }

  /** Changes a part of the filter. */
  async choose(part: Partial<Chosen>): Promise<void> {
    this.chosen = { ...this.chosen, ...part };
    this.#most = MOST;
    await this.load();
  }

  /** Shows every job of every company. */
  async chooseAll(): Promise<void> {
    await this.choose({ ...NOTHING, country: null });
  }

  async more(): Promise<void> {
    this.#most += MOST;
    await this.load();
  }

  /** Looks for companies by name, or by a link of their jobs. It asks no site. */
  async search(text: string): Promise<void> {
    this.#searched += 1;
    const searched = this.#searched;
    this.isFull = false;
    try {
      const isEmpty = text.trim() === "";
      const offers = isEmpty ? [] : await this.#core.searchCompanies(text, this.home);
      if (searched !== this.#searched) return;
      this.offers = offers;
      this.hasNoOffers = !isEmpty && offers.length === 0;
    } catch (error) {
      console.error(error);
      if (searched !== this.#searched) return;
      this.offers = [];
      this.hasNoOffers = false;
    }
  }

  /** Shows the first companies with jobs in the country of the person, or some more of them. It asks no site. */
  async showLocal(): Promise<void> {
    const { home } = this;
    if (home === null) return;
    const most = (this.local?.companies.length ?? 0) + MOST_LOCAL;
    try {
      this.local = await this.#core.localCompanies(home, most);
    } catch (error) {
      console.error(error);
    }
  }

  hideLocal(): void {
    this.local = undefined;
  }

  /**
   * Follows a company, and reads its jobs. The person can go on meanwhile.
   *
   * @returns Whether the person follows it now. Its site can still be about to answer.
   */
  async follow(board: string): Promise<boolean> {
    this.isFull = false;
    await this.steps.change(async () => {
      try {
        return await this.#core.follow(board);
      } catch (error) {
        if (!(error instanceof CoreError) || error.problem.kind !== "too_many_companies") throw error;
        this.isFull = true;
        return undefined;
      }
    });
    await this.load();
    const followed = this.#rowOf(board);
    if (!followed) return false;
    void this.check(followed.board);
    return true;
  }

  /** Whether the person follows the company of a board, as the last view says. */
  isFollowed(board: string): boolean {
    return this.#rowOf(board) !== undefined;
  }

  /** Sites do not look at the case of the name of a board, so a link can write it in another way. */
  #rowOf(board: string): CompanyRow | undefined {
    const name = board.toLowerCase();
    return this.view?.companies.find((company) => company.board.toLowerCase() === name);
  }

  /** Stops following a company. Undo brings it back with its jobs. */
  async unfollow(board: string): Promise<void> {
    if (!(await this.steps.change(() => this.#core.unfollow(board)))) return;
    if (this.chosen.board === board) this.chosen = { ...this.chosen, board: null };
    await this.load();
  }

  /** Asks the site of a company for its jobs. A site that does not answer is no reason to wait with anything else. */
  async check(board: string): Promise<void> {
    if (this.reading.includes(board)) return;
    this.reading = [...this.reading, board];
    try {
      await this.#core.checkCompany(board);
    } catch (error) {
      // The person can stop following a company before its site answers.
      if (!(error instanceof CoreError) || error.problem.kind !== "no_company") console.error(error);
    } finally {
      this.reading = this.reading.filter((one) => one !== board);
    }
    await this.load();
  }

  /** Reads one job from its site. */
  read({ board, id }: OpeningRow): Promise<LinkedJob> {
    return this.#core.readOpening(board, id);
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }
}

/** Gives the country of the profile. The page sets it, so this file needs no profile. */
export function companyStore(home: () => string | null): CompanyStore {
  return new CompanyStore(shared, home);
}
