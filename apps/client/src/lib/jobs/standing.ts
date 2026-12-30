import type { Texts } from "$lib/texts/en";
import type { DotShape } from "$lib/ui/shapes";
import type { Answers, Standing } from "./answers";

export const SHAPES: Readonly<Record<Standing, DotShape>> = {
  shown: "full",
  aside: "inner",
  unclear: "half",
  missing: "empty",
};

/** The words of a note, such as "Shown, 2". */
export function standingText(t: Texts["jobs"]["standing"], { standing, shown }: Answers): string {
  return standing === "shown" && shown > 1 ? `${t.shown}, ${String(shown)}` : t[standing];
}
