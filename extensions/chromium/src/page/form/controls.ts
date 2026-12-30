import { childrenOf, closest, parentOf, parentsOf, refuseStolenNames } from "./tree";
import { isSeen } from "./sight";

/** Elements of a page with a form. */
const MOST_NODES = 100_000;
const DEEPEST = 1_000;

/**
 * How the extension writes in a control.
 *
 * - `text`: letters.
 * - `select`: one or more options of the list of the browser.
 * - `list`: a text field that opens a list of the page.
 * - `choices`: radio buttons or checkboxes.
 * - `file`: a file.
 * - `none`: the person does it, because it is a button, or a control that only this page knows.
 */
export type Way = "text" | "select" | "list" | "choices" | "file" | "none";

/** One question of the page, with the elements that hold its answer. */
export interface Control {
  readonly way: Way;
  readonly elements: readonly [HTMLElement, ...HTMLElement[]];
}

/** The controls of a page, and how many of them each element around them has. */
export interface Controls {
  readonly all: readonly Control[];
  readonly count: (element: Element) => number;
}

/** They are actions, or hold what the page needs for itself. */
const NOT_QUESTIONS = new Set(["hidden", "submit", "button", "image", "reset"]);
const CHOICES = new Set(["radio", "checkbox"]);
/** Controls that a page draws by itself. */
const OWN =
  "[role=combobox], [role=textbox], [role=checkbox], [role=radio], [role=switch], [role=slider], [role=spinbutton], [aria-haspopup=listbox], [contenteditable]:not([contenteditable=false])";
const NATIVE = "input, textarea, select";

const isInput = (element: Element): element is HTMLInputElement => element instanceof HTMLInputElement;
export const isChoice = (element: Element): element is HTMLInputElement =>
  isInput(element) && CHOICES.has(element.type);
const isFile = (element: Element): boolean => isInput(element) && element.type === "file";

/** Tells whether an element can hold an answer, without looking at whether a person sees it. */
function isControl(element: Element): element is HTMLElement {
  if (!(element instanceof HTMLElement) || element.matches(":disabled, [aria-disabled=true]")) return false;
  if (isInput(element)) return !NOT_QUESTIONS.has(element.type);
  if (element.matches("textarea, select")) return true;
  // A drawn control around a real one is only its picture.
  return (
    element.matches(OWN) &&
    !element.querySelector(NATIVE) &&
    ![...parentsOf(element)].some((parent) => parent.matches(OWN))
  );
}

/** Every element of the page in its order, also inside the own trees of elements. */
export function elementsOf(root: Element): Element[] {
  const all: Element[] = [];
  const visit = (element: Element, depth: number): void => {
    all.push(element);
    if (all.length > MOST_NODES || depth > DEEPEST) throw new Error("the page is too big for one form");
    for (const child of childrenOf(element)) if (child instanceof Element) visit(child, depth + 1);
  };
  visit(root, 0);
  refuseStolenNames(all);
  return all;
}

function wayOf(element: HTMLElement): Way {
  if (element instanceof HTMLSelectElement) return "select";
  if (isFile(element)) return "file";
  if (isChoice(element)) return "choices";
  if (!isInput(element) && !(element instanceof HTMLTextAreaElement)) return "none";
  const opensList =
    element.matches(
      "[role=combobox], [aria-haspopup=listbox], [aria-autocomplete=list], [aria-autocomplete=both]",
    ) || closest(element, "[role=combobox]") !== undefined;
  if (opensList) return "list";
  return element.readOnly || (isInput(element) && ["password", "color", "range"].includes(element.type))
    ? "none"
    : "text";
}

/** Choices with one name in one form are one question. */
function groups(elements: readonly HTMLElement[]): Control[] {
  const controls: { way: Way; elements: [HTMLElement, ...HTMLElement[]] }[] = [];
  const byForm = new Map<unknown, Map<string, [HTMLElement, ...HTMLElement[]]>>();
  for (const element of elements) {
    const name = element.getAttribute("name") ?? "";
    if (isChoice(element) && name !== "") {
      const form = element.form ?? element.getRootNode();
      const names = byForm.get(form) ?? new Map<string, [HTMLElement, ...HTMLElement[]]>();
      byForm.set(form, names);
      const key = `${element.type} ${name}`;
      const group = names.get(key);
      if (group) {
        group.push(element);
        continue;
      }
      const own: [HTMLElement, ...HTMLElement[]] = [element];
      names.set(key, own);
      controls.push({ way: "choices", elements: own });
      continue;
    }
    // Drawn radio buttons say which group they are in.
    const drawn = element.matches("[role=radio]") ? closest(element, "[role=radiogroup]") : undefined;
    const last = controls.at(-1);
    if (drawn && last?.way === "none" && closest(last.elements[0], "[role=radiogroup]") === drawn) {
      last.elements.push(element);
      continue;
    }
    controls.push({ way: wayOf(element), elements: [element] });
  }
  return controls;
}

/** Counts the controls in each element around them. */
function counted(controls: readonly Control[]): (element: Element) => number {
  const counts = new Map<Element, number>();
  for (const { elements } of controls) {
    const around = new Set(elements.flatMap((element) => [element, ...parentsOf(element)]));
    for (const parent of around) counts.set(parent, (counts.get(parent) ?? 0) + 1);
  }
  return (element) => counts.get(element) ?? 0;
}

/**
 * Finds what a person sees in place of a hidden file field or choice. It has to belong to this field and no other: a
 * page could hide a consent next to a field that the person sees.
 */
function drawnFor(element: HTMLElement, count: Controls["count"]): Element | undefined {
  if (!isInput(element)) return undefined;
  const label = [...(element.labels ?? [])].find((one) => count(one) <= 1 && isSeen(one));
  if (label) return label;
  for (const parent of parentsOf(element)) {
    if (count(parent) > 1 || parent === document.body) return undefined;
    const isDrawn = isFile(element)
      ? parent.matches("[role=button], [role=group]") ||
        parent.querySelector("button, [role=button]") !== null
      : parent.matches("[role=radio], [role=checkbox], [role=switch]");
    if (isDrawn && isSeen(parent)) return parent;
  }
  return undefined;
}

/** The buttons that answer a question for a hidden choice, such as "Yes" and "No". */
export function answerButtons(element: Element): Element[] {
  const buttons = [...(parentOf(element)?.querySelectorAll(":scope > button") ?? [])];
  return buttons.length > 1 ? buttons.filter(isSeen) : [];
}

/** Finds the questions that a person can see and answer. */
export function controlsOf(elements: readonly Element[]): Controls {
  const possible = elements.filter(isControl).filter((element) => {
    return isChoice(element) || isFile(element) || isSeen(element);
  });
  const count = counted(groups(possible));
  const seen: HTMLElement[] = [];
  const pressed = new Set<HTMLElement>();
  for (const element of possible) {
    const isButtons = isChoice(element) && !isSeen(element) && answerButtons(element).length > 1;
    if (isButtons) pressed.add(element);
    if (isButtons || isSeen(element) || drawnFor(element, count)) seen.push(element);
  }
  const all = groups(seen).map((control) =>
    control.elements.some((element) => pressed.has(element)) ? { ...control, way: "none" as const } : control,
  );
  return { all, count: counted(all) };
}
