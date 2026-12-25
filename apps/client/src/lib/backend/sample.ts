import type { Backend } from "./backend";
import { commands } from "./commands";

/** Where the development server passes a command to the core. It matches `ADDRESS` in `vite.core.ts`. */
const ADDRESS = "/core";
/** The status of a command that failed as it can in the desktop app. It matches `FAILED` in `vite.core.ts`. */
const FAILED = 422;
/** Letters of a request that can end after its page. Browsers allow 64 KiB for all of them together. */
const LONGEST_LAST_TEXT = 16_384;

/**
 * The core with an invented person, for tests and screenshots in a browser. A release never has it.
 *
 * The address of the page chooses how it starts: `?person=ben-carter` has the profile of an invented person, and
 * `?not_kept=full` is an app that cannot use its data. `?page=` keeps the same core after a reload.
 */
export function sampleBackend(): Backend {
  const asked = new URLSearchParams(location.search);
  const page = {
    id: asked.get("page") ?? crypto.randomUUID(),
    person: asked.get("person"),
    not_kept: asked.get("not_kept"),
  };
  return {
    ...commands(async (command, input) => {
      const body = JSON.stringify({ page, command, input });
      const response = await fetch(ADDRESS, {
        method: "POST",
        // The page can close while the last text is on its way. A browser refuses it for something large, as a file.
        keepalive: body.length < LONGEST_LAST_TEXT,
        body,
      });
      if (response.status === FAILED) throw await response.json();
      if (!response.ok) throw new Error(await response.text());
      return response.json();
    }),
    showWindow: () => Promise.resolve(),
    // A page in a browser closes without asking. A test closes the window with this event.
    closing: () =>
      new Promise((resolve) => {
        addEventListener(
          "sample:close",
          () => {
            resolve();
          },
          { once: true },
        );
      }),
    stayOpen: () => Promise.resolve(),
    closeWindow: () => Promise.resolve(),
  };
}
