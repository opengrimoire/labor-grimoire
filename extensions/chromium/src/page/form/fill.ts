import type { FieldState, PageAnswer, PageForm, Writing } from "../../messages";
import { oneLine } from "../text";
import * as act from "./act";
import { answerIn, holds, isEmpty, seenPart, showsFile } from "./holds";
import { listOptions, readForm, type Field, type Reading } from "./read";
import { isStillThere, type Moment } from "./same";
import { isSeen } from "./sight";

/** Milliseconds that a list of the page gets to open, and all the lists of one reading together. */
const OPEN = 1_200;
/** Milliseconds that a list gets to open with the key, which many pages do not listen to. */
const OPEN_BY_KEY = 200;
const OPEN_ALL = 15_000;
/** Milliseconds between two looks at the page. */
const BLINK = 40;
/** Milliseconds that a page gets to take back an answer, without and with a file that it reads. */
const SETTLE = 300;
const SETTLE_FILE = 2_500;
const MOST_OPTIONS = 1_000;

/**
 * Text fields that empty themselves unless the person takes one of the options under them. Their page does not say it
 * in the way that others do.
 */
const SUGGESTING = [{ field: "input.location-input", options: ".dropdown-location" }];

const pause = (time: number): Promise<void> =>
  new Promise((resolve) => {
    setTimeout(resolve, time);
  });

/** Waits until something is there. */
async function until<T>(find: () => T | undefined, time: number): Promise<T | undefined> {
  const end = performance.now() + time;
  for (;;) {
    const found = find();
    if (found !== undefined || performance.now() > end) return found;
    await pause(BLINK);
  }
}

const wordsOf = (element: Element): string => oneLine(element.textContent);
const isTextField = (element: Element): element is HTMLInputElement | HTMLTextAreaElement =>
  element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;

/** Returns the one option with these words. Two of them are no answer. */
function only(options: readonly Element[], words: string): Element | undefined {
  const same = options.filter(
    (option) => wordsOf(option) === words && !option.matches("[aria-disabled=true]"),
  );
  return same.length === 1 ? same[0] : undefined;
}

/** What a field had before the extension wrote there. */
type Former =
  | { readonly is: "text"; readonly text: string }
  | { readonly is: "chosen"; readonly elements: readonly Element[] }
  | { readonly is: "nothing" }
  /** The field already had the answer, so there is nothing to bring back. */
  | { readonly is: "same" }
  /** The page keeps it in its own way, so nobody can bring it back. */
  | { readonly is: "lost" };

/** An answer that the extension wrote. */
interface Written {
  readonly former: Former;
  readonly writing: Writing;
  /** The page kept the answer for a while, so a later change is not a refusal. */
  wasKept: boolean;
}

/** The page hid a field, or asks for something else there, after the extension read it. */
class OtherField extends Error {
  constructor() {
    super("the field is not the one that the extension read");
  }
}

/** Tells whether the page shows the file of an answer. */
const isTaken = ({ writing: { file } }: Written): boolean => file !== undefined && showsFile(file.name);

function formerOf(field: Field): Former {
  const { way, elements } = field.control;
  const [first] = elements;
  if (first instanceof HTMLSelectElement) return { is: "chosen", elements: [...first.selectedOptions] };
  if (way === "choices") {
    return {
      is: "chosen",
      elements: elements.filter((one) => one instanceof HTMLInputElement && one.checked),
    };
  }
  if (way === "text" && isTextField(first)) return { is: "text", text: first.value };
  return isEmpty(field) ? { is: "nothing" } : { is: "lost" };
}

/** The mark on a field that the extension filled. */
class Mark {
  readonly #part: HTMLElement;
  readonly #former: readonly [string, string];

  constructor(part: HTMLElement) {
    this.#part = part;
    this.#former = [part.style.getPropertyValue("box-shadow"), part.style.getPropertyPriority("box-shadow")];
    // A line of a pencil, in the color of the text of the page.
    part.style.setProperty("box-shadow", "inset 0 -2px 0 currentcolor", "important");
  }

  remove(): void {
    this.#part.style.setProperty("box-shadow", ...this.#former);
  }
}

/** The form of a page while the extension works on it. It keeps what each field had before. */
export class OpenForm {
  readonly #id: number;
  #reading: Reading;
  readonly #written = new Map<number, Written>();
  readonly #marks = new Map<number, Mark>();
  /** What waits for a change of the person in each written field. It stays when the marks go. */
  readonly #watches = new Map<number, AbortController>();

  constructor(id: number) {
    this.#id = id;
    this.#reading = readForm(id);
  }

  get form(): PageForm {
    return this.#reading.form;
  }

  /** Opens lists of the page, reads their options and closes them. It chooses nothing. */
  async openLists(positions: readonly number[]): Promise<PageForm> {
    const { form } = this.#reading;
    if (form.is !== "form") return form;
    const fields = [...this.#reading.fields];
    const end = performance.now() + OPEN_ALL;
    for (const position of positions) {
      const field = this.#field(position);
      if (field?.control.way !== "list" || performance.now() > end) continue;
      const [first] = field.control.elements;
      const all = (await this.#open(first)).map(wordsOf).filter((text) => text !== "");
      act.leave(first);
      const options = all.slice(0, MOST_OPTIONS);
      const question = { ...field.question, options, is_cut: options.length < all.length };
      fields[position] = { ...field, options: [], question };
    }
    this.#reading = { form: { ...form, questions: fields.map(({ question }) => question) }, fields };
    return this.#reading.form;
  }

  /**
   * Writes answers in their fields.
   *
   * @param isChosen - The person pressed the button of this answer, so it can replace what the field has.
   */
  async write(writings: readonly Writing[], isChosen: boolean): Promise<FieldState[]> {
    const states: FieldState[] = [];
    for (const writing of writings) states.push(await this.#writeOne(writing, isChosen));
    const hasFile = writings.some(({ file }) => file !== undefined);
    await pause(hasFile ? SETTLE_FILE : SETTLE);
    // A page can change its fields after it read a file, so each one counts only now.
    return states.map((state, index) => {
      const position = writings[index]?.position;
      return state === "filled" && position !== undefined ? this.state(position) : state;
    });
  }

  /** Says how a field is now. It never says what is in it. */
  state(position: number): FieldState {
    const field = this.#field(position);
    const written = this.#written.get(position);
    // Some pages take the file and draw its name in place of the field.
    if (!field) return written && isTaken(written) ? "filled" : "gone";
    if (written) {
      const { writing } = written;
      if (holds(field, writing.written, writing.file?.name)) {
        written.wasKept = true;
        return "filled";
      }
      this.#unmark(position);
      // A list that the site draws gives no sign when the person chooses something else.
      if (!written.wasKept || isEmpty(field)) return "not_kept";
      this.#release(position);
    }
    if (field.control.way === "none") return "by_hand";
    return isEmpty(field) ? "empty" : "has_value";
  }

  /** Reads what the person wrote in a field that still asks the same. */
  answer(position: number): PageAnswer | null {
    const field = this.#field(position);
    if (!field || this.#written.has(position) || isEmpty(field) || !this.#isStill(field, "new")) return null;
    return answerIn(field) ?? null;
  }

  /** Brings back what the fields had. It returns those that the person has to look at. */
  async undo(): Promise<number[]> {
    const left: number[] = [];
    for (const [position, written] of [...this.#written].reverse()) {
      const { former, writing } = written;
      const field = this.#field(position);
      this.#release(position);
      if (!field && isTaken(written)) left.push(position);
      // What the person wrote after it stays.
      if (!field || !holds(field, writing.written, writing.file?.name)) continue;
      if (!(await this.#restore(field, former, writing))) left.push(position);
    }
    return left.sort((one, other) => one - other);
  }

  /** Shows a field to the person. */
  goTo(position: number): boolean {
    const field = this.#field(position);
    if (!field) return false;
    (seenPart(field) ?? field.control.elements[0]).scrollIntoView({ block: "center" });
    field.control.elements[0].focus({ preventScroll: true });
    return true;
  }

  /** Takes away the marks. The answers stay. */
  unmark(): void {
    for (const position of [...this.#marks.keys()]) this.#unmark(position);
  }

  /** Waits for a change of the person in a written field. */
  #watch(position: number, { control }: Field): void {
    this.#watches.get(position)?.abort();
    const watch = new AbortController();
    this.#watches.set(position, watch);
    const listener = (event: Event): void => {
      if (event.isTrusted) this.#release(position);
    };
    for (const element of control.elements) {
      element.addEventListener("input", listener, { signal: watch.signal });
      element.addEventListener("change", listener, { signal: watch.signal });
    }
  }

  /** The answer of a field does not belong to the extension any more. */
  #release(position: number): void {
    this.#unmark(position);
    this.#watches.get(position)?.abort();
    this.#watches.delete(position);
    this.#written.delete(position);
  }

  #unmark(position: number): void {
    this.#marks.get(position)?.remove();
    this.#marks.delete(position);
  }

  /** Finds a field again, also after the page drew it anew. Two equal fields are none. */
  #field(position: number): Field | undefined {
    const field = this.#reading.fields[position];
    if (!field || field.control.elements.every((element) => element.isConnected)) return field;
    const keyOf = ({ control, question: { section, label, input } }: Field): string =>
      JSON.stringify([section, label, input, control.way, control.elements[0].getAttribute("name")]);
    const key = keyOf(field);
    const isSame = (one: Field): boolean => keyOf(one) === key;
    if (this.#reading.fields.filter(isSame).length > 1) return undefined;
    const [again, ...others] = readForm(this.#id).fields.filter(isSame);
    if (!again || others.length > 0) return undefined;
    const isList = field.control.way === "list";
    if (!isList && JSON.stringify(again.question.options) !== JSON.stringify(field.question.options)) {
      return undefined;
    }
    const fields = [...this.#reading.fields];
    const found = { ...again, question: field.question };
    fields[position] = found;
    this.#reading = { ...this.#reading, fields };
    return found;
  }

  /** Reads the page anew, and tells whether the person still sees this field with the same question. */
  #isStill(field: Field, moment: Moment): boolean {
    return isStillThere(field, this.#reading, readForm(this.#id), moment);
  }

  #checkOf(field: Field, moment: Moment): act.Check {
    return () => {
      if (!this.#isStill(field, moment)) throw new OtherField();
    };
  }

  async #writeOne(writing: Writing, isChosen: boolean): Promise<FieldState> {
    const { position } = writing;
    const field = this.#field(position);
    if (!field) return "gone";
    if (field.control.way === "none") return "by_hand";
    const isHere = holds(field, writing.written, writing.file?.name);
    if (isHere && !this.#written.has(position)) {
      this.#written.set(position, { former: { is: "same" }, writing, wasKept: false });
      this.#watch(position, field);
      return "filled";
    }
    const isOwn = this.#written.has(position) && isHere;
    // Many pages take a file and empty the field.
    const isThere = !isEmpty(field) || (writing.file !== undefined && showsFile(writing.file.name));
    if (!isChosen && !isOwn && isThere) return "has_value";
    const before = this.#written.get(position);
    const former = before?.former ?? formerOf(field);
    this.#written.set(position, { former, writing, wasKept: false });
    try {
      if (!(await this.#put(field, writing))) {
        if (!before) this.#written.delete(position);
        return "not_kept";
      }
    } catch (error) {
      console.info(error);
      if (!before) this.#written.delete(position);
      // Without a change of the page, it has something around the field that a click could press.
      return error instanceof OtherField ? "gone" : "by_hand";
    }
    this.#unmark(position);
    const part = seenPart(field);
    if (part) this.#marks.set(position, new Mark(part));
    this.#watch(position, field);
    return "filled";
  }

  /** Writes one answer. It says whether the field could take it. */
  async #put(field: Field, { written, file }: Writing): Promise<boolean> {
    const { way, elements } = field.control;
    const [first] = elements;
    const check = this.#checkOf(field, "new");
    switch (written.as) {
      case "cv":
      case "letter": {
        if (way !== "file" || !(first instanceof HTMLInputElement) || !file) return false;
        const bytes = Uint8Array.from(atob(file.data), (letter) => letter.charCodeAt(0));
        act.attach(first, new File([bytes], file.name, { type: file.type }), check);
        return true;
      }
      case "checked":
        if (way !== "choices" || elements.length !== 1 || !(first instanceof HTMLInputElement)) return false;
        act.turn(first, written.checked, check);
        return true;
      case "text":
        if (!isTextField(first)) return false;
        if (way === "list") {
          const isFound = await this.#choose(field, first, () => listOptions(first), written.text);
          // Some lists ask their server only when they open, and typed words alone find nothing.
          return isFound || this.#takeFromList(first, written.text, check);
        }
        if (way !== "text" || (first.maxLength >= 0 && written.text.length > first.maxLength)) return false;
        for (const { field: known, options } of SUGGESTING) {
          if (!first.matches(known)) continue;
          return this.#choose(field, first, () => [...document.querySelectorAll(options)], written.text);
        }
        act.writeText(first, written.text, check);
        return true;
      case "options":
        return this.#putOptions(field, written.options, check);
    }
  }

  async #putOptions(field: Field, chosen: readonly number[], check: act.Check): Promise<boolean> {
    const { control, options, question } = field;
    const [first] = control.elements;
    if (control.way === "list") {
      const words = chosen.length === 1 && chosen[0] !== undefined ? question.options[chosen[0]] : undefined;
      return words !== undefined && this.#takeFromList(first, words, check);
    }
    const wanted = chosen.map((position) => options[position]);
    if (first instanceof HTMLSelectElement) {
      const found = wanted.filter((one) => one instanceof HTMLOptionElement);
      if (found.length !== chosen.length || (found.length > 1 && !first.multiple)) return false;
      act.chooseIn(first, found, check);
      return true;
    }
    const boxes = options.filter((one) => one instanceof HTMLInputElement);
    if (boxes.length !== options.length || wanted.includes(undefined)) return false;
    const turnedOn: HTMLInputElement[] = [];
    try {
      for (const box of boxes) {
        const isOn = wanted.includes(box);
        const isNew = isOn && !box.checked && box.type === "checkbox";
        if (box.type === "checkbox" || isOn) act.turn(box, isOn, check);
        if (isNew) turnedOn.push(box);
      }
    } catch (error) {
      // A part of an answer is not an answer.
      for (const box of turnedOn) act.turnOff(box);
      throw error;
    }
    return true;
  }

  /** Opens a list and takes the option with these words. */
  async #takeFromList(field: HTMLElement, words: string, check: act.Check): Promise<boolean> {
    await this.#open(field);
    const option = await until(() => only(listOptions(field).filter(isSeen), words), OPEN_BY_KEY);
    try {
      if (option) act.take(option, field, check);
    } finally {
      await pause(BLINK);
      act.leave(field);
    }
    return option !== undefined;
  }

  /** Writes a text and takes the option with the same words. Without one, the field is empty again. */
  async #choose(
    field: Field,
    input: HTMLInputElement | HTMLTextAreaElement,
    options: () => readonly Element[],
    text: string,
  ): Promise<boolean> {
    let isChosen = false;
    act.writeForOptions(input, text, this.#checkOf(field, "new"));
    try {
      const option = await until(() => only(options(), text), OPEN);
      // The input has the same words already, so its option says nothing new.
      if (option) act.take(option, input, this.#checkOf(field, "open"));
      isChosen = option !== undefined;
    } finally {
      if (!isChosen) act.empty(input);
      await pause(BLINK);
      act.complete(input);
    }
    return isChosen;
  }

  /** Opens the list of a field. Pages listen to different events, and the keyboard is the lightest one. */
  async #open(field: HTMLElement): Promise<Element[]> {
    const ready = (): Element[] | undefined => {
      const options = listOptions(field).filter(isSeen);
      return options.length > 0 ? options : undefined;
    };
    const already = ready();
    if (already) return already;
    act.openByKey(field);
    const byKey = await until(ready, OPEN_BY_KEY);
    if (byKey) return byKey;
    // A list that is open and still has no options waits for its page, and the mouse could close it.
    if (field.getAttribute("aria-expanded") !== "true") act.openByMouse(field);
    return (await until(ready, OPEN)) ?? [];
  }

  async #restore(field: Field, former: Former, { file }: Writing): Promise<boolean> {
    const { way, elements } = field.control;
    const [first] = elements;
    if (former.is === "same") return true;
    if (former.is === "lost") return false;
    if (former.is === "text") {
      if (isTextField(first)) act.bringBack(first, former.text);
      return isTextField(first) && first.value === former.text;
    }
    if (former.is === "chosen") {
      const check = this.#checkOf(field, "back");
      try {
        if (first instanceof HTMLSelectElement) {
          act.chooseIn(
            first,
            former.elements.filter((one) => one instanceof HTMLOptionElement),
            check,
          );
          return true;
        }
        const boxes = elements.filter((one) => one instanceof HTMLInputElement);
        const wasOn = (box: HTMLInputElement): boolean => former.elements.includes(box);
        for (const box of boxes) if (box.type === "checkbox" && !wasOn(box)) act.turnOff(box);
        for (const box of boxes) if (wasOn(box)) act.turn(box, true, check);
        // Nobody can turn off a radio button, also not the person.
        return boxes.every((box) => box.checked === wasOn(box));
      } catch (error) {
        console.info(error);
        return false;
      }
    }
    if (way === "file" && first instanceof HTMLInputElement) {
      act.detach(first);
      await pause(SETTLE);
      return file === undefined || !showsFile(file.name);
    }
    if (isTextField(first)) act.clear(first);
    await pause(BLINK);
    return isEmpty(field);
  }
}
