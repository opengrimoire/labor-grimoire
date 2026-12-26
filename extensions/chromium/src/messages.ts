import { integer, object, oneOf, string, variant, type Infer, type Schema } from "$lib/backend/schema";

/** Version of the messages. It matches `VERSION` in `crates/lg-host/src/message.rs`. */
export const VERSION = 1;

/** The browsers that the app has a name for. It matches `Browser` in `crates/lg-app/src/extension.rs`. */
export const BROWSERS = ["chrome", "chromium", "brave", "edge"] as const;
export type Browser = (typeof BROWSERS)[number];

/** What the extension asks the app for. It matches `Ask` in `crates/lg-app/src/browser.rs`. */
export interface Ask {
  readonly ask: "hello";
  readonly browser: Browser | null;
}

/** Why the app did not do something. It matches `Failure` in `crates/lg-host/src/message.rs`. */
export const FAILURES = [
  "closed",
  "old_app",
  "old_extension",
  "unreadable",
  "too_large",
  "not_kept",
  "refused",
  "not_ready",
  "no_job",
  "changed",
  "full",
] as const;

/** The browser cannot start the program of the app, so nobody answered. */
export const UNCONNECTED = "unconnected";
export type Failure = (typeof FAILURES)[number] | typeof UNCONNECTED;

const outcome = variant("is", {
  done: object({ is: oneOf("done"), value: (value) => value }),
  waits: object({ is: oneOf("waits") }),
  failed: object({ is: oneOf("failed"), why: oneOf(...FAILURES, UNCONNECTED) }),
});

/** What happened to a request. */
export type Outcome = Infer<typeof outcome>;

/** Reads an answer that the worker gives to the popup. */
export const readOutcome: Schema<Outcome> = outcome;

/** Reads an answer of the app. */
export const answer = object({ version: integer, id: integer, result: outcome });

/** The app, as it says hello. */
export const hello = object({ app: string });
