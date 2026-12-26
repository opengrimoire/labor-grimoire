import type { PageJob } from "../messages";

/** What the extension can do inside a page. The scripts of the page cannot reach it. */
export interface PageTools {
  /** The version of the extension that brought the tools. */
  readonly version: string;
  readonly readJob: () => PageJob;
}

declare global {
  var laborGrimoire: PageTools | undefined;
}
