import type { Backend } from "$lib/backend";

/** How long the window waits for the last texts before it asks, in milliseconds. */
export const PATIENCE = 3000;

/** Something that stores what the person did, one thing after another. */
interface Store {
  /** Ends when nothing waits. Gives whether everything is stored. */
  rest(): Promise<boolean>;
}

/** The end of the window. It closes when everything is stored, or when the person accepts to lose something. */
export class Closing {
  /** The person closes the window, and something is not stored. */
  isAsked = $state(false);
  #backend: Backend | undefined;

  /** Closes the window each time that the person asks for it, after the last text is stored. */
  async watch(backend: Backend, stores: readonly Store[]): Promise<void> {
    this.#backend = backend;
    for (;;) {
      await backend.closing();
      // From here on this page decides when the window closes.
      await backend.stayOpen();
      // Some fields store their text when the person leaves them.
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      const stored = Promise.all(stores.map((store) => store.rest())).then((all) => all.every(Boolean));
      const late = new Promise<"late">((resolve) => setTimeout(resolve, PATIENCE, "late"));
      const result = await Promise.race([stored, late]);
      if (result === true) {
        await backend.closeWindow();
        return;
      }
      this.isAsked = true;
      if (result === "late") void this.#closeAfter(stored);
    }
  }

  /** The person keeps the window. */
  stay(): void {
    this.isAsked = false;
  }

  /** The person closes the window without what is not stored. */
  async close(): Promise<void> {
    await this.#backend?.closeWindow();
  }

  /** Closes the window as soon as everything is stored, if the question is still there. */
  async #closeAfter(stored: Promise<boolean>): Promise<void> {
    if ((await stored) && this.isAsked) await this.close();
  }
}

export const closing = new Closing();
