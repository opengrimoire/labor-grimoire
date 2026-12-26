import type { FieldState, PageAnswer, PageForm, PageJob, Writing } from "../messages";

/** What the extension can do inside a page. The scripts of the page cannot reach it. */
export interface PageTools {
  /** The version of the extension that brought the tools. */
  readonly version: string;
  readonly readJob: () => PageJob;
  /** Reads the questions that a person sees. The page stays as it is. */
  readonly readForm: () => PageForm;
  /** Opens lists of the page to read their options, and closes them. */
  readonly openLists: (form: number, positions: readonly number[]) => Promise<PageForm>;
  /** Writes answers, and says how each field is after the page had time to change it. */
  readonly write: (
    form: number,
    writings: readonly Writing[],
    isChosen: boolean,
  ) => Promise<readonly FieldState[]>;
  /** Says how fields are, and never what is in them. */
  readonly states: (form: number, positions: readonly number[]) => readonly FieldState[];
  /** Reads the answer of the only field that the person chose to keep. */
  readonly answer: (form: number, position: number) => PageAnswer | null;
  /** Brings back what the fields had, and returns those that did not come back. */
  readonly undo: (form: number) => Promise<readonly number[]>;
  readonly goTo: (form: number, position: number) => boolean;
  /** Takes away the marks. The answers stay. */
  readonly unmark: (form: number) => void;
  /**
   * Keeps what the popup shows, because the popup closes and the worker sleeps. It is one text, because the browser
   * loses the fields with `null` of an object on its way to a page.
   */
  readonly remember: (form: number, shown: string) => void;
  /** The last text, or an empty one. */
  readonly remembered: () => string;
}

declare global {
  var laborGrimoire: PageTools | undefined;
}
