import type { PageForm, PageJob } from "../messages";

/** What the extension can do inside a page. The scripts of the page cannot reach it. */
export interface PageTools {
  /** The version of the extension that brought the tools. */
  readonly version: string;
  readonly readJob: () => PageJob;
  /** Reads the questions that a person sees. The page stays as it is. */
  readonly readForm: () => PageForm;
}

declare global {
  var laborGrimoire: PageTools | undefined;
}
