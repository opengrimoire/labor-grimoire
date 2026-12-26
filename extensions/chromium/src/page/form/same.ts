import type { Field, Reading } from "./read";
import { withoutMarks } from "./words";

/**
 * When the extension looks at a field again.
 *
 * - `new`: it gets an answer, or gives one.
 * - `open`: it has the letters of the answer, and its options are drawn, perhaps inside its own label.
 * - `back`: it gets back what it had. The words under it can be about the answer that goes away.
 */
export type Moment = "new" | "open" | "back";

const isOneControl = (one: Field, other: Field): boolean =>
  one.control.elements.length === other.control.elements.length &&
  one.control.elements.every((element, index) => element === other.control.elements[index]);

/**
 * Tells whether the title over a field says nothing new. It can say less. A page also takes a field away when it has
 * its file, and then the label that stays looks like the title of the next field.
 */
function isSameSection(before: string, now: string, gone: readonly string[]): boolean {
  if (before.includes(now)) return true;
  const words = withoutMarks(now);
  return gone.some(
    (label) =>
      label !== "" &&
      words.endsWith(label) &&
      before.includes(words.slice(0, words.length - label.length).replace(/: $/u, "")),
  );
}

/**
 * Tells whether the person still sees a field with the same question.
 *
 * A list loads its options when it opens. Under a text, pages write hints, errors and how many letters are left, so
 * those words count only for a box or a choice, where they can be the consent.
 *
 * @param before - The reading that the answers are for.
 * @param now - A new reading of the same page.
 */
export function isStillThere(field: Field, before: Reading, now: Reading, moment: Moment): boolean {
  const found = now.fields.find((one) => isOneControl(one, field));
  if (!found) return false;
  const { way } = field.control;
  const [old, today] = [field.question, found.question];
  if (found.control.way !== way || today.input !== old.input) return false;
  const isNamed = moment === "open" ? today.label.startsWith(old.label) : today.label === old.label;
  const hasHints = way === "text" || way === "list" || moment === "back";
  const hasSameOptions = way === "list" || JSON.stringify(today.options) === JSON.stringify(old.options);
  if (!isNamed || !hasSameOptions || (!hasHints && today.description !== old.description)) return false;
  const gone = before.fields.filter((one) => !now.fields.some((other) => isOneControl(one, other)));
  return isSameSection(
    old.section,
    today.section,
    gone.map(({ question }) => question.label),
  );
}
