import { CoreError, type Backend, type LinkProblem } from "$lib/backend";
import { JobStore, jobs as shared } from "./store.svelte";

/** The most links that one paste can bring. */
export const MOST_LINKS = 50;
/** Links that are read at the same time. Each site gets one request after another in any case. */
const AT_ONCE = 3;

/** Why a link did not become a new job. A `known` job is in the list already. */
export type LinkEnd =
  { readonly why: "known"; readonly id: string } | { readonly why: "not_saved" } | LinkProblem;

/** A link that the person pasted. It goes away when its job is in the list. */
export interface ReadLink {
  readonly link: string;
  readonly isReading: boolean;
  /** What happened the last time. */
  readonly end: LinkEnd | undefined;
}

/** What happened last, for a screen reader. Without an end, the job with this name is saved. */
export interface Heard {
  readonly name: string;
  readonly end: LinkEnd | undefined;
}

/** Reads links in the background. The person can paste the next one or go to another page. */
export class Reading {
  /** In the order in which the person pasted them. */
  links = $state.raw<readonly ReadLink[]>([]);
  heard = $state.raw<Heard>();
  #backend: Backend | undefined;
  readonly #jobs: JobStore;
  #running = 0;
  /** How the links that wait for a free place go on. */
  readonly #waiting: (() => void)[] = [];

  constructor(jobs: JobStore) {
    this.#jobs = jobs;
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Reads links and saves their jobs. A link that is in the list already is tried again. */
  async add(links: readonly string[]): Promise<void> {
    await Promise.all(links.map((link) => this.#add(link, links.length === 1)));
  }

  /** Takes a link off the list. When the site did not answer yet, its job is not saved. */
  remove(link: string): void {
    this.links = this.links.filter((one) => one.link !== link);
  }

  /** @param opens - Whether a job that is saved already opens, which only makes sense for one link. */
  async #add(link: string, opens: boolean): Promise<void> {
    const there = this.links.find((one) => one.link === link);
    if (there?.isReading) return;
    const row: ReadLink = { link, isReading: true, end: there?.end };
    this.links = there ? this.links.map((one) => (one === there ? row : one)) : [...this.links, row];
    this.heard = undefined;
    if (this.#running >= AT_ONCE) await new Promise<void>((resolve) => this.#waiting.push(resolve));
    this.#running += 1;
    try {
      if (this.links.includes(row)) await this.#read(row, opens);
    } finally {
      this.#running -= 1;
      this.#waiting.shift()?.();
    }
  }

  /** Reads one link and shows how it ended, when the person did not take it off the list before. */
  async #read(row: ReadLink, opens: boolean): Promise<void> {
    let end: LinkEnd | undefined;
    let { link: name } = row;
    try {
      const linked = await this.#core.readLink(row.link);
      if (!this.links.includes(row)) return;
      if (linked.kind === "found") {
        const added = await this.#jobs.addFound(linked.job);
        if (typeof added === "string") end = { why: added };
        else if (added.isNew) name = added.name;
        else end = { why: "known", id: added.id };
      } else if (opens) {
        this.remove(row.link);
        await this.#jobs.open(linked.id);
        return;
      } else end = { why: "known", id: linked.id };
    } catch (error) {
      if (error instanceof CoreError && error.problem.kind === "link") end = error.problem.detail;
      else {
        console.error(error);
        end = { why: "not_saved" };
      }
    }
    this.heard = { name, end };
    this.links = this.links.flatMap((one) => {
      if (one !== row) return [one];
      return end ? [{ link: row.link, isReading: false, end }] : [];
    });
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("The core has not started");
    return this.#backend;
  }
}

/** The links of this window. */
export const reading = new Reading(shared);
