import type { LetterPart, LetterView, Place } from "$lib/backend";

/** What a letter needs before it can go out. */
export type Missing = "why" | "language" | "signs";

/** The first thing that the letter needs, or nothing when it is ready. */
export function missingOf(view: LetterView): Missing | undefined {
  if (view.ready !== null) return undefined;
  const all = [...view.parts, ...view.facts];
  // The reason comes first, because only the person can write it.
  if (textOf(view, "why").trim() === "") return "why";
  return all.find(({ trouble }) => trouble !== null)?.trouble ?? undefined;
}

function textOf(view: LetterView, place: Place): string {
  return view.parts.find((part) => part.place === place)?.text ?? "";
}

/** Something that the person can do with a part, besides writing in it. */
export type PartAction = "keep" | "usual" | "remove";

/** The parts that have words of the app in every letter. They match `usual` in `crates/lg-document/src/letter.rs`. */
const USUAL: readonly Place[] = ["greeting", "purpose", "lead", "farewell"];

export function actionsOf({ place, text, from, trouble }: LetterPart): readonly PartAction[] {
  if (USUAL.includes(place)) return from.is === "here" ? ["usual"] : [];
  if (text === "") return [];
  const canKeep = from.is === "here" && place !== "why" && trouble !== "language";
  return canKeep ? ["keep", "remove"] : ["remove"];
}

/** Whether the page adds the name of the person under the farewell, as `compose` in the core does. */
export function signsWithName(view: LetterView, name: string): boolean {
  const farewell = textOf(view, "farewell");
  return farewell !== "" && name !== "" && !farewell.includes(name);
}
