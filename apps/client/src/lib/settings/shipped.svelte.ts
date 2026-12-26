import type { About, Backend } from "$lib/backend";
import type { Credit } from "./credits";

/** What this version of the app is, which hosts it can ask, and the licenses of its parts. */
class Shipped {
  /** Nothing until the core answers. */
  about = $state.raw<About>();
  /** Nothing until the person wants to see them. */
  credits = $state.raw<readonly Credit[]>();
  /** The licenses could not be read. */
  isUnread = $state(false);

  /** Reads what never changes while the app is open. */
  async start(backend: Backend): Promise<void> {
    try {
      this.about = await backend.about();
    } catch (error) {
      console.error(error);
    }
  }

  async loadCredits(): Promise<void> {
    this.isUnread = false;
    try {
      this.credits = (await import("./credits")).CREDITS;
    } catch (error) {
      console.error(error);
      this.isUnread = true;
    }
  }
}

export const shipped = new Shipped();
