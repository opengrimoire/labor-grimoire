import { drawnWords } from "../text";
import { answerButtons, isChoice, type Control, type Controls } from "./controls";
import { isSeen } from "./sight";
import { closest, named, parentOf, parentsOf } from "./tree";

/** What a page writes around a question. */
export interface Words {
  readonly label: string;
  readonly description: string;
  readonly isMarked: boolean;
}

/** Marks of a required field. */
const MARKS = /^[\s*✱＊]+|[\s*✱＊:]+$/gu;
const REQUIRED = /[*✱＊]\s*$|\((?:required|obligatorio|requerido)\)\s*$/iu;

const oneLine = (text: string): string => text.replaceAll(/\s+/gu, " ").trim();
const withoutMarks = (text: string): string => oneLine(text).replaceAll(MARKS, "");

/** The words of an element that names a control, and whether a person sees them. */
interface Name {
  readonly text: string;
  readonly isShown: boolean;
  readonly isMarked: boolean;
}
const NOBODY: Name = { text: "", isShown: false, isMarked: false };

/**
 * The text of an element without the parts that hold a control. The choice of a person is drawn next to a list of the
 * page, and the name of their file next to the file field.
 */
function textBeside(element: Element, control: Control): string {
  const isOpen = control.way === "text" || control.way === "select" || control.way === "choices";
  return drawnWords(
    element,
    (part) => !isOpen && part !== element && control.elements.some((one) => part.contains(one)),
  );
}

function nameFrom(elements: readonly Element[], control: Control): Name {
  if (elements.length === 0) return NOBODY;
  const shown = oneLine(elements.map((element) => textBeside(element, control)).join(" "));
  // A label for screen readers has no drawn text. An element around the control could hold an answer.
  const isAround = elements.some((element) => control.elements.some((one) => element.contains(one)));
  const raw = isAround ? shown : oneLine(elements.map((element) => element.textContent).join(" "));
  const text = withoutMarks(shown === "" ? raw : shown);
  return { text, isShown: withoutMarks(shown) !== "", isMarked: REQUIRED.test(raw) };
}

/** The name that the page itself connects with an element. */
function ownName(element: HTMLElement, control: Control): Name {
  const byId = nameFrom(named(element, "aria-labelledby"), control);
  if (byId.text !== "") return byId;
  const labels = "labels" in element && element.labels instanceof NodeList ? [...element.labels] : [];
  const byLabel = nameFrom(
    labels.filter((label): label is HTMLElement => label instanceof HTMLElement),
    control,
  );
  if (byLabel.text !== "") return byLabel;
  const text = element.getAttribute("aria-label") ?? "";
  return { text: withoutMarks(text), isShown: false, isMarked: REQUIRED.test(text) };
}

/** The name of a group that has only this question. */
function groupName(control: Control, count: Controls["count"]): Name {
  const group = closest(control.elements[0], "fieldset, [role=group], [role=radiogroup]");
  if (!group || count(group) !== 1 || !control.elements.every((element) => group.contains(element)))
    return NOBODY;
  const legend = group.querySelector(":scope > legend");
  const name = nameFrom([...named(group, "aria-labelledby"), ...(legend ? [legend] : [])], control);
  if (name.text !== "") return name;
  const text = group.getAttribute("aria-label") ?? "";
  return { text: withoutMarks(text), isShown: false, isMarked: REQUIRED.test(text) };
}

/** The nearest drawn text before or after a control, in the smallest part of the page that has only this one. */
function nearText(control: Control, count: Controls["count"], side: "before" | "after"): Name {
  const [first] = control.elements;
  const place = side === "before" ? Node.DOCUMENT_POSITION_FOLLOWING : Node.DOCUMENT_POSITION_PRECEDING;
  const labels = new Set(
    control.elements.length > 1 || control.way === "file" ? control.elements.flatMap(labelsOf) : [],
  );
  let inner: Element = first;
  for (const parent of parentsOf(first)) {
    if (count(parent) !== 1 || parent === document.body) break;
    const from = inner;
    inner = parent;
    if (!control.elements.every((element) => parent.contains(element))) continue;
    const raw = drawnWords(
      parent,
      (part) => part === from || labels.has(part) || (from.compareDocumentPosition(part) & place) !== 0,
    );
    const lines = raw.split("\n").filter((line) => line !== "");
    const text = withoutMarks((side === "before" ? lines.at(0) : lines.at(-1)) ?? "");
    if (text !== "") return { text: withoutMarks(raw), isShown: true, isMarked: REQUIRED.test(oneLine(raw)) };
  }
  return NOBODY;
}

const labelsOf = (element: HTMLElement): Node[] =>
  element instanceof HTMLInputElement ? [...(element.labels ?? [])] : [];

/** Tells whether a text is drawn on a control of the page, where the choice of the person can be. */
function isInside(text: Element, { way, elements: [first] }: Control): boolean {
  if (way !== "list" && way !== "none") return false;
  const [words, field] = [text.getBoundingClientRect(), first.getBoundingClientRect()];
  return words.top < field.bottom && words.bottom > field.top;
}

/** The words of one of several choices. */
export function choiceText(element: HTMLElement, control: Control): string {
  const alone: Control = { way: control.way, elements: [element] };
  const own = ownName(element, alone);
  if (own.text !== "") return own.text;
  const drawn = oneLine(drawnWords(element));
  if (drawn !== "") return drawn;
  // Only this choice, and not the question around all of them.
  const parent = parentOf(element);
  return parent && control.elements.every((one) => one === element || !parent.contains(one))
    ? oneLine(drawnWords(parent))
    : "";
}

const joined = (...texts: readonly string[]): string =>
  [...new Set(texts.filter((text) => text !== ""))].join("\n");

/** Finds what the page asks with a control. A question without words stays without them. */
export function wordsOf(control: Control, count: Controls["count"]): Words {
  const [first] = control.elements;
  const group = groupName(control, count);
  const help = nameFrom(
    named(first, "aria-describedby").filter((help) => isSeen(help) && !isInside(help, control)),
    control,
  ).text;
  // Its type says what it is, also when its words do not.
  const type = first.getAttribute("type")?.toLowerCase() === "password" ? "password" : "";
  const isFile = control.way === "file";
  const isMany = control.elements.length > 1;
  const isButtons = answerButtons(first).length > 1;
  const own = isMany ? NOBODY : ownName(first, control);

  // What is drawn next to a list can be what the person chose.
  const canLook = control.way !== "list" && (control.way !== "none" || isButtons);
  const isBox = isChoice(first) && !isMany && !isButtons;
  const near = (side: "before" | "after"): Name => (canLook ? nearText(control, count, side) : NOBODY);

  // The label of a file field often says "Attach", and the words before it say which file it is.
  let names: readonly Name[];
  if (isFile) names = [group.text === "" ? near("before") : group, own];
  else if (isMany || isButtons) names = [group.isShown ? group : near("before"), group, own];
  else if (isBox) names = [own, near("after"), near("before"), group];
  else names = [own, group, own.isShown || group.isShown ? NOBODY : near("before")];
  const placeholder = { ...NOBODY, text: first.getAttribute("placeholder") ?? "" };
  const name = names.find(({ text }) => text !== "") ?? placeholder;
  const rest = names.map(({ text }) => text).filter((text) => text !== name.text);
  return {
    label: oneLine(name.text),
    description: joined(...rest, help, type),
    isMarked: names.some(({ isMarked }) => isMarked),
  };
}
