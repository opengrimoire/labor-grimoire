import type { JobRow } from "$lib/backend";
import { fold } from "$lib/ui/options";
import { titleOf } from "./names";

/** A row with all its words in one text that can be compared. */
export interface Findable {
  readonly row: JobRow;
  readonly text: string;
}

/**
 * Prepares rows to be found.
 *
 * @param stateOf - The state of a row, in the words of the page.
 */
export function findable(rows: readonly JobRow[], stateOf: (row: JobRow) => string): readonly Findable[] {
  return rows.map((row) => ({
    row,
    text: fold([titleOf(row), row.about.company, row.about.place, stateOf(row)].join("\n")),
  }));
}

/** The rows that have every typed word, in any order. A word can be only its first letters or a part of it. */
export function find(rows: readonly Findable[], typed: string): readonly JobRow[] {
  const words = fold(typed)
    .split(/\s+/u)
    .filter((word) => word !== "");
  return rows.filter(({ text }) => words.every((word) => text.includes(word))).map(({ row }) => row);
}
