import type { Backend } from "./backend";
import { commands } from "./commands";
import type { SavedCv } from "./cv";
import { CoreError } from "./errors";

/** Where the development server passes a command to the core. It matches `ADDRESS` in `vite.core.ts`. */
const ADDRESS = "/core";
/** The status of a command that failed as it can in the desktop app. It matches `FAILED` in `vite.core.ts`. */
const FAILED = 422;
/** Letters of a request that can end after its page. Browsers allow 64 KiB for all of them together. */
const LONGEST_LAST_TEXT = 16_384;
/** Tells a test what the interface asked of the window. */
function told(name: string): Promise<void> {
  dispatchEvent(new Event(`sample:${name}`));
  return Promise.resolve();
}

/** An invented mistake in a file. */
const DIFFERENCE = { at: 3, expected: "Python and Terraform", found: "Pyth on and Terraform" };

/**
 * The core with an invented person, for tests and screenshots in a browser. A release never has it.
 *
 * The address of the page chooses how it starts: `?person=ben-carter` has the profile of an invented person, and
 * `?not_kept=full` is an app that cannot use its data. `?page=` keeps the same core after a reload. A browser has no
 * dialog to save a file, so `?save=` says what happens there: `closed`, `refused`, or `different` for a file that does
 * not say what the CV says. Without it the file is saved.
 */
export function sampleBackend(): Backend {
  let isMaximized = false;
  const asked = new URLSearchParams(location.search);
  const page = {
    id: asked.get("page") ?? crypto.randomUUID(),
    person: asked.get("person"),
    not_kept: asked.get("not_kept"),
  };
  const core = commands(async (command, input) => {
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
  });
  const end = asked.get("save");
  /** How the dialog to save a file ends here. */
  function ended<T>(file: T | null): T | null {
    if (end === "refused") throw new CoreError({ kind: "save" });
    return end === "closed" ? null : file;
  }
  /** The same for a document, which can also say something else than it should. */
  function endedCv(file: SavedCv | null): SavedCv | null {
    const saved = ended(file);
    return saved && end === "different" ? { ...saved, difference: DIFFERENCE } : saved;
  }

  return {
    ...core,
    saveCv: async (id, kind, title) => endedCv(await core.saveCv(id, kind, title)),
    saveLetter: async (id, kind, title) => endedCv(await core.saveLetter(id, kind, title)),
    saveTable: async (language, title) => ended(await core.saveTable(language, title)),
    saveBackup: async (title) => ended(await core.saveBackup(title)),
    // A test can read what the bar asks of the window from the events.
    window: {
      minimize: () => told("minimize"),
      toggleMaximized: () => {
        isMaximized = !isMaximized;
        dispatchEvent(new Event("resize"));
        return Promise.resolve();
      },
      isMaximized: () => Promise.resolve(isMaximized),
      move: () => told("move"),
      resize: (edge) => told(edge),
      close: () => told("close"),
    },
    showWindow: () => Promise.resolve(),
    // A page in a browser closes without asking. A test closes the window with this event, and gets another one.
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
    closeWindow: () => {
      dispatchEvent(new Event("sample:closed"));
      return Promise.resolve();
    },
  };
}
