import { tick } from "svelte";
import { jobs } from "$lib/jobs/store.svelte";
import {
  activeTab,
  added,
  firstTabs,
  moved,
  placed,
  removed,
  reopened,
  type Page,
  type Place,
  type Tab,
  type Tabs,
} from "./tabs";

/** The parts of the settings. */
export const SECTIONS = [
  "general",
  "documents",
  "extension",
  "help",
  "connections",
  "data",
  "shortcuts",
  "about",
] as const;
export type Section = (typeof SECTIONS)[number];

/** What the field of the bar opens: a new tab, or another place in the tab that shows. */
export type Going = "new" | "here";

/**
 * The tabs and what stands over them. `JobStore` has the job of the tab that shows, and the other tabs keep the name of
 * theirs.
 */
class Shell {
  #tabs = $state.raw<Tabs>(firstTabs("today"));
  /** The open part of the settings. */
  settings = $state<Section>();
  /** The person looks for a place. */
  going = $state<Going>();
  /** How far each tab was scrolled when the person left it. */
  readonly #heights = new Map<number, number>();
  /** The part of the page that scrolls. */
  body: HTMLElement | undefined;

  /** Says that an element is the part of the page that scrolls. */
  readonly scrolls = (element: HTMLElement): (() => void) => {
    this.body = element;
    return () => {
      if (this.body === element) this.body = undefined;
    };
  };

  /** The tabs, with the job that the open one shows now. */
  readonly list: readonly Tab[] = $derived(
    this.#tabs.list.map((tab) => (tab.id === this.#tabs.active ? { ...tab, ...this.#now(tab) } : tab)),
  );
  readonly active: Tab = $derived(activeTab({ ...this.#tabs, list: this.list }));
  readonly canReopen = $derived(this.#tabs.closed.length > 0);

  start(page: Page): void {
    this.#tabs = firstTabs(page);
  }

  /** What the open tab shows now. The profile never shows a job. */
  #now({ page }: Tab): Place {
    if (page === "profile") return { page };
    return { page, job: jobs.opened, among: jobs.among };
  }

  /** Changes the tabs, and shows the place of the open one. */
  #change(next: (tabs: Tabs) => Tabs): void {
    const from = this.active;
    if (this.body) this.#heights.set(from.id, this.body.scrollTop);
    this.#tabs = next({ ...this.#tabs, list: this.list });
    this.going = undefined;
    const to = activeTab(this.#tabs);
    if (to.id !== from.id || to.job !== from.job) void this.#show(to);
  }

  async #show({ id, job, among = [] }: Tab): Promise<void> {
    // A job of a tab behind can be gone.
    if (job !== undefined && jobs.row(job)) void jobs.open(job, { among });
    else jobs.close();
    await tick();
    if (this.active.id === id && this.body) this.body.scrollTop = this.#heights.get(id) ?? 0;
  }

  activate(id: number): void {
    this.#change((tabs) => ({ ...tabs, active: id }));
  }

  /** Shows a tab by its position. Without one there, nothing happens. */
  activateAt(at: number): void {
    const tab = this.list.at(at);
    if (tab) this.activate(tab.id);
  }

  /** Shows the tab beside the open one. After the last one comes the first. */
  step(way: 1 | -1): void {
    const at = this.list.findIndex(({ id }) => id === this.active.id);
    this.activateAt((at + way) % this.list.length);
  }

  /** Shows a page: in the open tab when it has it, in the tab that has it, or in a new one. */
  open(page: Page): void {
    if (this.active.page === page) {
      this.#change((tabs) => placed(tabs, tabs.active, { page }));
      return;
    }
    const tab =
      this.list.find((one) => one.page === page && one.job === undefined) ??
      this.list.find((one) => one.page === page);
    if (tab) this.activate(tab.id);
    else this.add({ page });
  }

  /** Shows where a job changed: the tab that has it open, or the list of the jobs. */
  showJob(job: string): void {
    const tab = this.list.find((one) => one.job === job);
    if (tab) this.activate(tab.id);
    else if (this.active.page !== "jobs") this.open("jobs");
  }

  /** Opens a tab. */
  add(place: Place, where: { after?: number; shows?: boolean } = {}): void {
    this.#change((tabs) => added(tabs, place, where));
  }

  /** Opens a job in a tab of its own, behind the open one. */
  addBehind(job: string): void {
    this.add({ page: "jobs", job }, { after: this.active.id, shows: false });
  }

  /** Shows a place in the open tab. */
  goHere(place: Place): void {
    this.#change((tabs) => placed(tabs, tabs.active, place));
  }

  close(ids: readonly number[] = [this.active.id]): void {
    this.#change((tabs) => removed(tabs, ids));
  }

  reopen(): void {
    this.#change(reopened);
  }

  /** Puts the keyboard at the top of the page, when what it was on is gone. */
  focusTitle(): void {
    document.querySelector<HTMLElement>("#tab-page h1")?.focus();
  }

  move(id: number, to: number): void {
    this.#tabs = moved(this.#tabs, id, to);
  }
}

export const shell = new Shell();
