import type { Backend, ExtensionView } from "$lib/backend";

/** What the app is doing with the extension, or what it could not do. */
export type Doing = "nothing" | "connecting" | "unread" | "unwritten" | "unshown";

/** The extension on this computer. It is the one owner of {@link Doing}. */
export class ExtensionStore {
  /** Nothing before the first answer, and when the app keeps no data. */
  view = $state.raw<ExtensionView | null>(null);
  doing = $state<Doing>("nothing");
  #backend: Backend | undefined;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Looks again at the browsers. */
  async look(): Promise<void> {
    if (this.doing === "connecting") return;
    const before = this.doing;
    await this.#try("unread", async (core) => {
      this.view = await core.extension();
    });
    // The person still has to read what the app could not do.
    if (this.doing === "nothing" && before !== "unread") this.doing = before;
  }

  /** Writes the folder, and connects the browsers that are there now. */
  async connect(): Promise<void> {
    if (this.doing === "connecting") return;
    this.doing = "connecting";
    await this.#try("unwritten", async (core) => {
      this.view = await core.connectBrowsers();
    });
  }

  /** Shows the folder, so the person can drag it. */
  async show(): Promise<void> {
    await this.#try("unshown", (core) => core.showExtension());
  }

  async #try(failure: Doing, work: (core: Backend) => Promise<void>): Promise<void> {
    try {
      if (!this.#backend) throw new Error("The extension has no core");
      await work(this.#backend);
      this.doing = "nothing";
    } catch (error) {
      console.error(error);
      this.doing = failure;
    }
  }
}

export const extension = new ExtensionStore();
