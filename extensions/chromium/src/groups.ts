import type { FilledField, FilledForm } from "./messages";

/** The groups of the popup, in their order. */
export const GROUPS = ["filled", "confirm", "open", "yours"] as const;
export type Group = (typeof GROUPS)[number];

/** Why a field needs the person. */
export type Reason =
  /** The page has something there that the extension did not write. */
  | "has_value"
  /** The person answered it on the page. */
  | "answered"
  /** The person answered it on the page, and other forms can use the answer. */
  | "reusable"
  /** The app has the answer for other forms. */
  | "kept"
  | "not_kept"
  | "by_hand"
  | "gone"
  | "no_file"
  | "unknown";

/** A field as the popup shows it. */
export interface Row {
  /** The position in the form. */
  readonly position: number;
  readonly label: string;
  /** The answer that the app has, or an empty text. */
  readonly text: string;
  readonly reason: Reason | undefined;
}

function placeOf({ is, state, reuse }: FilledField): readonly [Group, Reason | undefined] {
  if (is === "yours") return ["yours", undefined];
  if (is === "unknown") return ["open", "unknown"];
  if (is === "open") {
    if (state === "gone") return ["open", "gone"];
    if (reuse === "kept") return ["open", "kept"];
    if (state !== "has_value") return ["open", undefined];
    return ["open", reuse === "possible" ? "reusable" : "answered"];
  }
  switch (state) {
    case "filled":
      return ["filled", undefined];
    case "has_value":
      // Only a press of the person writes over what the field has.
      return ["confirm", "has_value"];
    case "empty":
    case null:
      return ["confirm", undefined];
    case "not_kept":
    case "by_hand":
    case "gone":
    case "no_file":
      return ["open", state];
  }
}

/** Puts each field of a form in its group, in the order of the page. */
export function groupsOf(form: FilledForm): Readonly<Record<Group, readonly Row[]>> {
  const groups: Record<Group, Row[]> = { filled: [], confirm: [], open: [], yours: [] };
  for (const [position, field] of form.fields.entries()) {
    const [group, reason] = placeOf(field);
    groups[group].push({ position, label: field.label, text: field.text, reason });
  }
  return groups;
}

/** Whether the page went on to something else, for example the next step of the same form. */
export function isGone(form: FilledForm): boolean {
  const states = form.fields.flatMap(({ state }) => (state === null || state === "no_file" ? [] : [state]));
  return states.length > 0 && states.every((state) => state === "gone");
}
