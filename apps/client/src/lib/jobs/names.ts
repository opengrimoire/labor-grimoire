import type { JobRow } from "$lib/backend";

/** The title of a job. Without one, the first words of its text tell which job it is. */
export function titleOf({ about, opening }: JobRow): string {
  return about.title || opening;
}

/** The title and the company of a job, for a place that shows it alone. */
export function nameOf(row: JobRow): string {
  const { company } = row.about;
  return company === "" ? titleOf(row) : `${titleOf(row)}, ${company}`;
}
