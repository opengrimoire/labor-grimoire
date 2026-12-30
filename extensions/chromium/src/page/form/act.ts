import { closest, parentsOf } from "./tree";

/**
 * The only file of the extension that touches a page. It never presses a button or a link, and never sends the key that
 * sends a form. A rule of the repository keeps clicks and events out of the other files.
 */

/** What acts when a click reaches it. A click also reaches everything around its target. */
const ACTIONS = "button, a, area, summary, [type=submit], [type=image], [type=reset], [type=button]";
const TEXT_FIELDS = "input, textarea";

type TextField = HTMLInputElement | HTMLTextAreaElement;

/**
 * Throws when a field is not the one that the answer is for. A page can change a field at any event, also at its focus,
 * so this runs right before the answer, with nothing of the page in between.
 */
export type Check = () => void;
/** For an empty text and for what the field had before, which say nothing new to the page. */
const nothingNew: Check = () => undefined;

/** Refuses a click that could press something of the page. */
function refuseActions(target: Element, others: string): void {
  if (closest(target, `${ACTIONS}, ${others}`))
    throw new Error("a click here would press something of the page");
}

const tell = (element: Element, event: Event): boolean => element.dispatchEvent(event);
const changed = (element: Element): void => {
  tell(element, new Event("change", { bubbles: true, composed: true }));
};

function pressWithMouse(target: Element): void {
  for (const name of ["mousedown", "mouseup", "click"]) {
    tell(target, new MouseEvent(name, { bubbles: true, cancelable: true, composed: true, button: 0 }));
  }
}

/** Sends a letter, a digit or one of two keys that no page sends a form with. */
function pressKey(target: Element, key: string): void {
  if (!/^(?:[\p{L}\p{N}]|ArrowDown|Backspace)$/u.test(key)) throw new Error("this key could send a form");
  tell(
    target,
    new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true, composed: true }),
  );
}

/** Goes to a field. Under an open popup the page has no focus, and the browser does not tell the page about it. */
function enter(element: HTMLElement): void {
  element.focus({ preventScroll: true });
  if (document.hasFocus()) return;
  tell(element, new FocusEvent("focus", { composed: true }));
  tell(element, new FocusEvent("focusin", { bubbles: true, composed: true }));
}

/** Leaves a field, which closes its list and lets the page look at the answer. */
export function leave(element: HTMLElement): void {
  const isTold = document.hasFocus();
  element.blur();
  if (isTold) return;
  tell(element, new FocusEvent("blur", { composed: true }));
  tell(element, new FocusEvent("focusout", { bubbles: true, composed: true }));
}

function type(element: TextField, text: string): void {
  element.value = text;
  const event = { bubbles: true, composed: true, data: text, inputType: "insertText" };
  tell(element, new InputEvent("input", event));
}

/** Writes a text over what the field has. */
export function writeText(element: TextField, text: string, check: Check): void {
  enter(element);
  check();
  type(element, text);
  changed(element);
  leave(element);
}

/** Writes in a field that offers options for the letters, and stays there. */
export function writeForOptions(element: TextField, text: string, check: Check): void {
  enter(element);
  check();
  type(element, text);
  // Some pages look for options only after a key.
  const key = text.at(-1) ?? "";
  if (/^[\p{L}\p{N}]$/u.test(key)) pressKey(element, key);
}

/** Takes out the letters that found no option, and stays there. */
export function empty(element: TextField): void {
  writeForOptions(element, "", nothingNew);
}

/** Brings back the text that the field had. */
export function bringBack(element: TextField, text: string): void {
  writeText(element, text, nothingNew);
}

/** Chooses options of a list of the browser. */
export function chooseIn(list: HTMLSelectElement, chosen: readonly HTMLOptionElement[], check: Check): void {
  enter(list);
  check();
  if (list.multiple) for (const option of list.options) option.selected = chosen.includes(option);
  else list.selectedIndex = chosen[0]?.index ?? -1;
  tell(list, new Event("input", { bubbles: true, composed: true }));
  changed(list);
  leave(list);
}

/** Turns a radio button or a checkbox on or off. A radio button never turns off by itself. */
export function turn(box: HTMLInputElement, isOn: boolean, check: Check): void {
  if (box.checked === isOn) return;
  if (box.type !== "checkbox" && !(box.type === "radio" && isOn)) throw new Error("this is not a choice");
  for (const parent of parentsOf(box)) {
    if (parent.matches(ACTIONS)) throw new Error("a click here would press something of the page");
  }
  check();
  box.click();
}

/** Turns off a checkbox that the extension turned on. */
export function turnOff(box: HTMLInputElement): void {
  turn(box, false, nothingNew);
}

function setFiles(field: HTMLInputElement, files: FileList): void {
  field.files = files;
  tell(field, new Event("input", { bubbles: true, composed: true }));
  changed(field);
}

/** Attaches a file. */
export function attach(field: HTMLInputElement, file: File, check: Check): void {
  const data = new DataTransfer();
  data.items.add(file);
  check();
  setFiles(field, data.files);
}

/** Takes the file out of a field. */
export function detach(field: HTMLInputElement): void {
  setFiles(field, new DataTransfer().files);
}

/** Asks a field to open its list, as the keyboard does. */
export function openByKey(field: HTMLElement): void {
  enter(field);
  pressKey(field, "ArrowDown");
}

/** Asks a field to open its list, as the mouse does. */
export function openByMouse(field: HTMLElement): void {
  if (!field.matches(TEXT_FIELDS)) throw new Error("only a text field opens its list");
  for (const parent of parentsOf(field)) {
    if (parent.matches(ACTIONS)) throw new Error("a click here would press something of the page");
  }
  pressWithMouse(field);
}

/** Takes an option of the list of a field. */
export function take(option: Element, field: HTMLElement, check: Check): void {
  refuseActions(option, TEXT_FIELDS);
  // A label passes a click to its field, and a page can write any field there.
  for (const part of [option, ...parentsOf(option)]) {
    if (part instanceof HTMLLabelElement && part.control && part.control !== field) {
      throw new Error("a click here would press something of the page");
    }
  }
  check();
  pressWithMouse(option);
}

/** Tells the page that the answer of a field with a list is complete. */
export function complete(field: HTMLElement): void {
  changed(field);
  leave(field);
}

/** Asks a field with a list to forget its choice. Not every page does it. */
export function clear(field: TextField): void {
  enter(field);
  if (field.value !== "") type(field, "");
  pressKey(field, "Backspace");
  complete(field);
}
