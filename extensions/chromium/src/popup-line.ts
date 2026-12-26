import { readOutcome, UNCONNECTED, type Failure, hello } from "./messages";

/** The message of the popup to the worker when it opens. */
export const HELLO = "hello";

/** Whether the app answers. */
export type Reach =
  { readonly is: "open"; readonly app: string } | { readonly is: "failed"; readonly why: Failure };

/** Asks the worker whether the app is there. */
export async function reach(send: (message: string) => Promise<unknown>): Promise<Reach> {
  try {
    const outcome = readOutcome(await send(HELLO), "outcome");
    if (outcome.is === "done") return { is: "open", app: hello(outcome.value, "hello").app };
    return { is: "failed", why: outcome.is === "failed" ? outcome.why : "closed" };
  } catch (error) {
    console.error(error);
    return { is: "failed", why: UNCONNECTED };
  }
}

/** Reads which version a manifest has, with the mark of its files. */
function versionOf(manifest: unknown): string | undefined {
  if (typeof manifest !== "object" || manifest === null || !("version_name" in manifest)) return undefined;
  return typeof manifest.version_name === "string" ? manifest.version_name : undefined;
}

/**
 * Tells whether the app wrote a newer extension than the one that runs. The browser keeps the old one until somebody
 * loads it again.
 *
 * @param running - The manifest of the extension that runs.
 * @param read - Reads the manifest in the folder.
 */
export async function isOld(running: unknown, read: () => Promise<unknown>): Promise<boolean> {
  try {
    const written = versionOf(await read());
    return written !== undefined && written !== versionOf(running);
  } catch (error) {
    console.error(error);
    return false;
  }
}
