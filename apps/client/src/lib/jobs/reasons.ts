import type { CvLine, CvView } from "$lib/backend";
import type { Texts } from "$lib/texts/en";

/** Says why a line is on the CV. The requirements that it answers have their own words. */
export function reasonText(t: Texts["jobs"]["sheet"], line: CvLine): string {
  return line.reasons.flatMap(({ reason }) => (reason === "answers" ? [] : [t.reasons[reason]])).join(" ");
}

/** The person keeps the line on the CV. */
export function isKept(line: CvLine): boolean {
  return line.reasons.some(({ reason }) => reason === "kept");
}

/** The lines of one job or section after one of them moves by some places, or nothing when it cannot. */
export function moved(view: CvView, id: string, by: -1 | 1): string[] | undefined {
  const group = view.groups.find((ids) => ids.includes(id));
  if (!group) return undefined;
  const from = group.indexOf(id);
  const other = group[from + by];
  if (other === undefined) return undefined;
  return group.map((one, at) => (at === from ? other : at === from + by ? id : one));
}
