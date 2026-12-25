import type { Backend } from "./backend";
import { commands } from "./commands";

/** Where the development server passes a command to the core. It matches `ADDRESS` in `vite.core.ts`. */
const ADDRESS = "/core";
/** The status of a command that failed as it can in the desktop app. It matches `FAILED` in `vite.core.ts`. */
const FAILED = 422;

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
      const response = await fetch(ADDRESS, {
        method: "POST",
        // The page can close while the last text is on its way.
        keepalive: true,
        body: JSON.stringify({ page, command, input }),
      });
      if (response.status === FAILED) throw await response.json();
      if (!response.ok) throw new Error(await response.text());
      return response.json();
    }),
    showWindow: () => Promise.resolve(),
  };
}
