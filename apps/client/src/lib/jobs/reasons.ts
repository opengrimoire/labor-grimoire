import type { CvLine, CvView, JobChange, Side } from "$lib/backend";
import type { Texts } from "$lib/texts/en";

/** Says why a line is on the CV. The requirements that it answers have their own words. */
export function reasonText(t: Texts["jobs"]["sheet"], line: CvLine): string {
  return line.reasons.flatMap(({ reason }) => (reason === "answers" ? [] : [t.reasons[reason]])).join(" ");
}

/** The person keeps the line on the CV. */
export function isKept(line: CvLine): boolean {
  return line.reasons.some(({ reason }) => reason === "kept");
}

/** Moves a line by one place in its job or section, or gives nothing when it is already at the end. */
export function moved(view: CvView, id: string, by: Side): readonly JobChange[] | undefined {
  const among = view.groups.find((ids) => ids.includes(id));
  if (!among) return undefined;
  const other = among[among.indexOf(id) + (by === "up" ? -1 : 1)];
  return other === undefined ? undefined : [{ change: "move", id, by, among }];
}
