import type { PageAnswer, Question, Written } from "../../messages";
import { drawnWords } from "../text";
import type { Field } from "./read";
import { isSeen } from "./sight";
import { childrenOf, named, parentsOf } from "./tree";

/**
 * What a field has now. The extension looks at it only in fields that it writes, and what the person typed never leaves
 * the page.
 */

/** A list of the page has no taller field than this, in pixels. More is a part with other things. */
const TALLEST_FIELD = 120;
/** The most letters of an answer in the app. It matches `LONGEST_ANSWER` in `crates/lg-forms/src/answer.rs`. */
const LONGEST_ANSWER = 10_000;
const FIELDS = "input:not([type=hidden], [aria-hidden=true]), select, textarea";
/** The digits that make two phones the same, because a page can write the prefix of the country in its own way. */
const PHONE_DIGITS = 7;

const oneLine = (text: string): string => text.replaceAll(/\s+/gu, " ").trim();
/** Two texts are the same when only spaces, case or accents are different. */
const plain = (text: string): string =>
  oneLine(text).normalize("NFD").replaceAll(/\p{M}/gu, "").toLowerCase();
const digits = (text: string): string => text.replaceAll(/\D/gu, "");

/** A list that says these words has no choice yet. */
const NO_CHOICE =
  /^(?:please )?(?:select|choose|pick|seleccionar?|selecciona|seleccione|elegir|elige|elija|escoge)(?: (?:an?|one|your|una?|tu|su))?(?: (?:option|answer|value|item|opci[oó]n|respuesta|valor))?\s*(?:\.{3}|…)?$/iu;

/** The words that a page draws on a field with a list, which are its choice or a hint. */
function drawnOn(field: HTMLElement): readonly { readonly text: string; readonly isHint: boolean }[] {
  const box = field.getBoundingClientRect();
  const middle = (box.top + box.bottom) / 2;
  const names = named(field, "aria-labelledby");
  let around: Element = field;
  for (const parent of parentsOf(field)) {
    if (parent.getBoundingClientRect().height > TALLEST_FIELD) break;
    if (parent.querySelectorAll(FIELDS).length > 1) break;
    around = parent;
  }
  const found: { text: string; isHint: boolean }[] = [];
  const visit = (element: Element): void => {
    if (element.matches("label, [role=listbox], button") || names.includes(element)) return;
    // A page can write "+52" as two texts that touch.
    let text = "";
    const keep = (): void => {
      const { top, bottom } = element.getBoundingClientRect();
      if (text.trim() !== "" && top <= middle && bottom >= middle && isSeen(element)) {
        const isHint = /placeholder/iu.test(`${element.id} ${element.getAttribute("class") ?? ""}`);
        found.push({ text: oneLine(text), isHint });
      }
      text = "";
    };
    for (const child of childrenOf(element)) {
      if (child instanceof Text) text += child.data;
      if (!(child instanceof Element)) continue;
      keep();
      visit(child);
    }
    keep();
  };
  visit(around);
  return found;
}

/** Tells whether a field has no answer. What the extension cannot tell counts as an answer. */
export function isEmpty({ control: { way, elements } }: Field): boolean {
  const [first] = elements;
  if (first instanceof HTMLSelectElement) {
    return [...first.selectedOptions].every((option) => option.disabled || option.value === "");
  }
  if (way === "choices") return !elements.some((one) => one instanceof HTMLInputElement && one.checked);
  if (first instanceof HTMLInputElement && way === "file") return (first.files?.length ?? 0) === 0;
  if (!(first instanceof HTMLInputElement || first instanceof HTMLTextAreaElement)) return false;
  // A field of numbers with letters says that it is empty.
  if (first.value !== "" || first.validity.badInput) return false;
  return way !== "list" || drawnOn(first).every(({ text, isHint }) => isHint || NO_CHOICE.test(text));
}

function isSameText(field: HTMLInputElement | HTMLTextAreaElement, text: string): boolean {
  if (oneLine(field.value) === oneLine(text)) return true;
  if (field.type !== "tel") return false;
  const [now, wanted] = [digits(field.value), digits(text)];
  if (Math.min(now.length, wanted.length) < PHONE_DIGITS) return false;
  return now.endsWith(wanted) || wanted.endsWith(now);
}

/** Tells whether a list shows a choice. The country of a phone often shows only a part of its option. */
function showsChoice(field: HTMLElement, option: string): boolean {
  const own = field instanceof HTMLInputElement ? [field.value] : [];
  const wanted = plain(option);
  return [...own, ...drawnOn(field).map(({ text, isHint }) => (isHint ? "" : text))]
    .map(plain)
    .some(
      (text) => text === wanted || (/^\+\d+$/u.test(text) && wanted.split(/[\s(),]+|(?=\+)/u).includes(text)),
    );
}

/** Tells whether the page shows the name of a file, because many pages take the file and empty the field. */
export function showsFile(name: string): boolean {
  const stem = name.replace(/\.[a-z]+$/iu, "");
  return drawnWords(document.body).includes(stem);
}

/** Tells whether a field has what the extension wrote. */
export function holds({ control, options, question }: Field, written: Written, file?: string): boolean {
  const { way, elements } = control;
  const [first] = elements;
  if (written.as === "cv" || written.as === "letter") {
    if (!(first instanceof HTMLInputElement) || file === undefined) return false;
    return [...(first.files ?? [])].some(({ name }) => name === file) || showsFile(file);
  }
  if (written.as === "checked") return first instanceof HTMLInputElement && first.checked === written.checked;
  if (written.as === "text") {
    if (!(first instanceof HTMLInputElement || first instanceof HTMLTextAreaElement)) return false;
    return way === "list" ? showsChoice(first, written.text) : isSameText(first, written.text);
  }
  const chosen = written.options;
  if (way === "list") return chosen.length === 1 && showsChoice(first, textOf(question, chosen[0]));
  return options.every((option, position) => isOn(option) === chosen.includes(position));
}

const textOf = (question: Question, position: number | undefined): string =>
  (position === undefined ? undefined : question.options[position]) ?? "";

/** Tells whether an option of the page is chosen. */
const isOn = (option: Element): boolean =>
  option instanceof HTMLOptionElement
    ? option.selected
    : option instanceof HTMLInputElement && option.checked;

/**
 * Reads what the person wrote in a field that they chose to keep. It gives nothing when the field is of another kind, or
 * when it does not show exactly one of its options.
 */
export function answerIn({ control, options, question }: Field): PageAnswer | undefined {
  const { way, elements } = control;
  const [first] = elements;
  if (way === "text") {
    if (!(first instanceof HTMLInputElement || first instanceof HTMLTextAreaElement)) return undefined;
    const text = first.value.trim();
    return text === "" || text.length > LONGEST_ANSWER ? undefined : { is: "text", text };
  }
  if (question.input === "checkbox") {
    return first instanceof HTMLInputElement ? { is: "checked", checked: first.checked } : undefined;
  }
  const chosen =
    way === "list"
      ? question.options.filter((option) => showsChoice(first, option))
      : question.options.filter((_, position) => {
          const option = options[position];
          return option !== undefined && isOn(option);
        });
  const isClear = way === "list" ? chosen.length === 1 : chosen.length > 0;
  return isClear ? { is: "options", options: chosen } : undefined;
}

/** Tells whether an element is the drawn box of one field. */
const hasLine = (element: Element): boolean =>
  Number.parseFloat(getComputedStyle(element).borderBottomWidth) > 0 &&
  element.getBoundingClientRect().height <= TALLEST_FIELD;

/** Finds what a person sees of a field, to put a mark there. */
export function seenPart({ control: { elements } }: Field): HTMLElement | undefined {
  const chosen = elements.find((one) => one instanceof HTMLInputElement && one.checked) ?? elements[0];
  const labels = chosen instanceof HTMLInputElement ? [...(chosen.labels ?? [])] : [];
  const isBox = chosen.matches("[type=radio], [type=checkbox], [type=file]");
  // A field with a list is often only as wide as its letters.
  const own = isBox ? labels.find(isSeen) : [chosen, ...parentsOf(chosen)].find(hasLine);
  const parts = [own, chosen, ...parentsOf(chosen)];
  return parts.find((part): part is HTMLElement => part instanceof HTMLElement && isSeen(part));
}
