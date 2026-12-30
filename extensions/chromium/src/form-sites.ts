/** How long the person can think about the question of the browser. */
const LONGEST_WAIT = 2 * 60 * 1000;

/** The browser stops a worker that did nothing for 30 seconds, and what waits in it would be lost. */
const AWAKE = 20 * 1000;

/** What an address of the manifest looks like: a site, and all its pages. */
const ALL_PAGES = "/*";

/** What the extension needs from the permissions of the browser. */
export interface Permissions {
  /** The sites that the manifest lets the extension ask for, as the manifest writes them. */
  readonly sites: readonly string[];
  readonly has: (site: string) => Promise<boolean>;
  /** Asks the browser for something small, so the worker does not stop. */
  readonly stayAwake: () => void;
}

/** The sites of application forms that a page can show inside a frame. The browser asks the person for each one. */
export class FormSites {
  readonly #permissions: Permissions;
  readonly #waiting = new Map<string, (isAllowed: boolean) => void>();

  constructor(permissions: Permissions) {
    this.#permissions = permissions;
  }

  /** Tells whether a site is one of those that the extension can ask for. */
  isKnown(site: string): boolean {
    return this.#permissions.sites.includes(site + ALL_PAGES);
  }

  /** Names the system of a site of forms, such as "greenhouse.io". Any other site is its own system. */
  systemOf(site: string): string {
    return this.isKnown(site) ? new URL(site).hostname.split(".").slice(-2).join(".") : site;
  }

  /** Returns the first site of forms that the extension cannot read yet. */
  async closed(sites: readonly string[]): Promise<string | undefined> {
    for (const site of sites) {
      if (this.isKnown(site) && !(await this.#permissions.has(site + ALL_PAGES))) return site;
    }
    return undefined;
  }

  /** Waits until the person allows a site. A person who says no, or nothing, ends it after a while. */
  async allowed(site: string): Promise<boolean> {
    if (!this.isKnown(site)) return false;
    this.#waiting.get(site)?.(false);
    return new Promise((resolve) => {
      const end = (isAllowed: boolean): void => {
        clearTimeout(clock);
        clearInterval(awake);
        if (this.#waiting.get(site) === end) this.#waiting.delete(site);
        resolve(isAllowed);
      };
      const clock = setTimeout(end, LONGEST_WAIT, false);
      const awake = setInterval(this.#permissions.stayAwake, AWAKE);
      this.#waiting.set(site, end);
      // The browser asks nothing for a site that the person allowed before, and it can answer before this waits.
      void this.#permissions.has(site + ALL_PAGES).then((isAllowed) => {
        if (isAllowed) end(true);
      });
    });
  }

  /** Takes note of what the person allowed. */
  allow(sites: readonly string[]): void {
    for (const site of sites) this.#waiting.get(site.slice(0, -ALL_PAGES.length))?.(true);
  }
}
