/** What a tab can show. */
export const PAGES = ["today", "jobs", "find", "profile"] as const;
export type Page = (typeof PAGES)[number];

/** One tab of the bar. */
export interface Tab {
  readonly id: number;
  readonly page: Page;
  /** The job that is open in the tab. Without one, it shows the page itself. */
  readonly job?: string | undefined;
  /** The applications that the person reviews one after another in the tab. */
  readonly among?: readonly string[] | undefined;
}

/** Where a new tab goes. */
export type Place = Pick<Tab, "page" | "job" | "among">;

/** The tabs of the bar and the one that shows. There is always one. */
export interface Tabs {
  readonly list: readonly Tab[];
  /** Name of the tab that shows. */
  readonly active: number;
  /** Tabs that the person closed, with the last one at the end, and where they were. */
  readonly closed: readonly { readonly place: Place; readonly at: number }[];
  /** Name of the next tab. */
  readonly next: number;
}

/** Tabs that can come back. */
const MOST_CLOSED = 20;

/** Every page in a tab of its own, with one of them open. */
export function firstTabs(page: Page): Tabs {
  const list = PAGES.map((one, id) => ({ id, page: one }));
  return { list, active: PAGES.indexOf(page), closed: [], next: list.length };
}

/** The tab that shows. */
export function activeTab({ list, active }: Tabs): Tab {
  const tab = list.find(({ id }) => id === active) ?? list[0];
  if (!tab) throw new Error("the bar has no tab");
  return tab;
}

/** Shows another place in a tab. */
export function placed(tabs: Tabs, id: number, place: Place): Tabs {
  return { ...tabs, list: tabs.list.map((tab) => (tab.id === id ? { id, ...place } : tab)) };
}

/** Opens a tab after another one, or at the end. */
export function added(
  tabs: Tabs,
  place: Place,
  { after, shows = true }: { after?: number; shows?: boolean } = {},
): Tabs {
  const at = after === undefined ? -1 : tabs.list.findIndex(({ id }) => id === after);
  return inserted(tabs, place, at < 0 ? tabs.list.length : at + 1, shows);
}

function inserted(tabs: Tabs, place: Place, at: number, shows: boolean): Tabs {
  const tab = { id: tabs.next, ...place };
  return {
    ...tabs,
    list: tabs.list.toSpliced(at, 0, tab),
    active: shows ? tab.id : tabs.active,
    next: tabs.next + 1,
  };
}

/** Closes tabs. The last one stays, and the neighbor of a closed tab shows. */
export function removed(tabs: Tabs, ids: readonly number[]): Tabs {
  let { list, active, closed } = tabs;
  for (const id of ids) {
    const at = list.findIndex((tab) => tab.id === id);
    const tab = list[at];
    if (!tab || list.length === 1) continue;
    const { page, job, among } = tab;
    list = list.toSpliced(at, 1);
    closed = [...closed, { place: { page, job, among }, at }].slice(-MOST_CLOSED);
    if (active === id) active = (list[at] ?? list[at - 1] ?? tab).id;
  }
  return { ...tabs, list, active, closed };
}

/** Brings back the last closed tab. */
export function reopened(tabs: Tabs): Tabs {
  const last = tabs.closed.at(-1);
  if (!last) return tabs;
  const at = Math.min(last.at, tabs.list.length);
  return { ...inserted(tabs, last.place, at, true), closed: tabs.closed.slice(0, -1) };
}

/** Puts a tab at another position. */
export function moved(tabs: Tabs, id: number, to: number): Tabs {
  const tab = tabs.list.find((one) => one.id === id);
  if (!tab) return tabs;
  return { ...tabs, list: tabs.list.filter((one) => one !== tab).toSpliced(to, 0, tab) };
}
