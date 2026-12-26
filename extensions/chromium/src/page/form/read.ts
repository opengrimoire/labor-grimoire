import type { PageForm, Question } from "../../messages";
import { drawnWords, oneLine } from "../text";
import { answerButtons, controlsOf, elementsOf, isChoice, type Control, type Controls } from "./controls";
import { isInside, isPageSeen, isSeen } from "./sight";
import { childrenOf, closest, named } from "./tree";
import { choiceText, wordsOf } from "./words";

/** The most questions of a form. It matches `MOST_QUESTIONS` in `lg-forms`. */
const MOST_QUESTIONS = 300;
/** The most options of a question. It matches `MOST_OPTIONS` in `lg-forms`. */
const MOST_OPTIONS = 1_000;
/** The most letters of all the questions, so that a message has less than the 1 MB of the line to the app. */
const MOST_LETTERS = 300_000;
/** The longest text that is the title of the fields after it, and not an explanation. */
const LONGEST_TITLE = 80;
/** A form with so few questions beside a bigger one is something else, such as a newsletter. */
const FEW = 2;
const MOST_FRAMES = 20;

const HEADINGS = "h1, h2, h3, h4, h5, h6, [role=heading]";
/** The words of a question, or a part of the form that the person can add. */
const NO_TITLE = "label, button, [role=button]";
const ELSEWHERE = "nav, footer, [role=search], [role=navigation], [role=contentinfo]";

/** A question of the page with what the extension needs to answer it. */
export interface Field {
  readonly control: Control;
  readonly question: Question;
  /** The element of each option, in the order of the question. */
  readonly options: readonly Element[];
}

/** A form as it was at one moment. */
export interface Reading {
  readonly form: PageForm;
  readonly fields: readonly Field[];
}

/** The options that a list already has, before anybody opens it. */
export function listOptions(element: Element): Element[] {
  const lists = [...named(element, "aria-controls"), ...named(element, "aria-owns")];
  return lists.flatMap((list) => [...list.querySelectorAll("[role=option]")]);
}

/** The options of a question with their words. The first line of a list often only says "Select". */
function optionsOf(control: Control): { element: Element; text: string }[] {
  const [first] = control.elements;
  if (first instanceof HTMLSelectElement) {
    return [...first.options]
      .filter((option) => !option.disabled && !(option.value === "" && option.index === 0))
      .map((option) => ({ element: option, text: option.label.trim() }))
      .filter(({ text }) => text !== "");
  }
  const buttons = isChoice(first) ? answerButtons(first) : [];
  const drawn = control.way === "none" && buttons.length > 1 ? buttons : [];
  if (drawn.length > 0) return drawn.map((element) => ({ element, text: element.textContent.trim() }));
  if (control.way === "list") {
    return listOptions(first).map((element) => ({ element, text: element.textContent.trim() }));
  }
  if (control.elements.length === 1 && !first.matches("[type=radio], [role=radio]")) return [];
  return control.elements.map((element) => ({ element, text: choiceText(element, control) }));
}

function inputOf({ way, elements: [first] }: Control, options: number): Question["input"] {
  if (first instanceof HTMLSelectElement) return first.multiple ? "choices" : "choice";
  if (way === "file") return "file";
  if (way === "list" || first.matches("[type=radio], [role=radio], [role=combobox], [aria-haspopup=listbox]"))
    return "choice";
  if (first.matches("[type=checkbox], [role=checkbox], [role=switch]")) {
    // Buttons such as "Yes" and "No" over a hidden checkbox are a choice.
    if (way === "none" && options > 1) return "choice";
    return options > 1 ? "choices" : "checkbox";
  }
  if (first.matches("[type=date]")) return "date";
  return first.matches("textarea, [contenteditable], [aria-multiline=true]") ? "long_text" : "text";
}

/** Finds the title over each question, in the order of the page. */
function sections(root: Element, { all, count }: Controls): Map<Element, string> {
  const titles = new Map<Element, string>();
  const firsts = new Set<Element>(all.map(({ elements }) => elements[0]));
  let heading = "";
  let title = "";
  const take = (text: string): void => {
    // Before the first question, a page writes about the job.
    if (titles.size === 0) return;
    if (text !== "" && text.length <= LONGEST_TITLE && !text.includes("\n") && !text.startsWith("*"))
      title = oneLine(text);
  };
  const visit = (element: Element): void => {
    if (firsts.has(element)) titles.set(element, [heading, title].filter((text) => text !== "").join(": "));
    const inside = count(element);
    // The words of one question are its label.
    const isShared = inside > 1;
    const before = title;
    for (const child of childrenOf(element)) {
      if (child instanceof Text) {
        if (isShared) take(oneLine(child.data));
        continue;
      }
      if (!(child instanceof Element)) continue;
      if (child.matches(HEADINGS)) {
        // The first title of a page is the name of the job.
        heading = child.matches("h1") ? "" : oneLine(drawnWords(child)).slice(0, LONGEST_TITLE);
        title = "";
      } else if (count(child) > 0 || child.querySelector(HEADINGS)) {
        visit(child);
      } else if (isShared && !child.matches(NO_TITLE) && !child.querySelector(NO_TITLE)) {
        take(drawnWords(child));
      }
    }
    title = before;
  };
  visit(root);
  return titles;
}

/** Leaves out a search, a sign-in and small forms beside the application. */
function ofApplication(controls: readonly Control[]): Control[] {
  const own = controls.filter(
    ({ elements: [first] }) =>
      !first.matches("[type=search], [role=searchbox]") && !closest(first, ELSEWHERE),
  );
  const forms = new Map<Element | undefined, Control[]>();
  for (const control of own) {
    const form = closest(control.elements[0], "form");
    forms.set(form, [...(forms.get(form) ?? []), control]);
  }
  const most = Math.max(0, ...[...forms.values()].map((group) => group.length));
  const isOther = (group: readonly Control[]): boolean =>
    group.length <= FEW && most > FEW && !group.some(({ way }) => way === "file");
  const others = new Set(
    [...forms].filter(([form, group]) => form && isOther(group)).flatMap(([, group]) => group),
  );
  return own.filter((control) => !others.has(control));
}

/** Tells whether the page says that a control needs an answer. */
const isDemanded = ({ elements }: Control): boolean =>
  elements.some((element) => element.matches(":required, [aria-required=true]")) ||
  closest(elements[0], "[role=radiogroup], [role=group]")?.getAttribute("aria-required") === "true";

/** Tells whether a field for a file refuses a PDF and takes a Word file. */
function takesOnlyWord({ way, elements: [first] }: Control): boolean {
  if (way !== "file") return false;
  const accepted = (first.getAttribute("accept") ?? "").toLowerCase();
  return /\.docx|wordprocessingml/u.test(accepted) && !/pdf|\*\/\*|application\/\*/u.test(accepted);
}

/** The other sites that some frames show. */
function sitesOf(frames: readonly HTMLIFrameElement[]): string[] {
  const sites = frames
    .map((frame) => URL.parse(frame.src, document.baseURI))
    .filter((address) => address !== null)
    .filter((address) => ["http:", "https:"].includes(address.protocol) && address.origin !== location.origin)
    .map((address) => address.origin);
  return [...new Set(sites)].slice(0, MOST_FRAMES);
}

/**
 * Reads the questions that a person sees on the page. It changes nothing, and it never reads what the person typed or
 * chose.
 */
export function readForm(id: number): Reading {
  const elements = elementsOf(document.documentElement);
  const page = `${location.origin}${location.pathname}`;
  const about = { is: "form", id, page, is_inside: isInside() } as const;
  if (!isPageSeen()) {
    return { form: { ...about, questions: [], docx: [], frames: [], hidden_frames: [] }, fields: [] };
  }
  // A form can be in a frame.
  const all = elements.filter((element) => element instanceof HTMLIFrameElement);
  const seen = new Set(all.filter(isSeen));
  const frames = sitesOf([...seen]);
  const hidden_frames = sitesOf(all.filter((frame) => !seen.has(frame)));
  const found = controlsOf(elements);
  const controls = ofApplication(found.all);
  if (controls.length > MOST_QUESTIONS) return { form: { is: "too_big" }, fields: [] };
  const titles = sections(document.documentElement, found);
  const read = controls.map((control) => {
    const options = optionsOf(control);
    const kept = options.slice(0, MOST_OPTIONS);
    const words = wordsOf(control, found.count);
    return {
      control,
      words,
      options: kept,
      isCut: kept.length < options.length,
      isDemanded: isDemanded(control),
    };
  });
  // A page that marks nothing does not say which answers it needs.
  const saysIt = read.some(({ words, isDemanded }) => words.isMarked || isDemanded);
  const fields = read.map(({ control, words, options, isCut, isDemanded }): Field => {
    return {
      control,
      options: options.map(({ element }) => element),
      question: {
        section: titles.get(control.elements[0]) ?? "",
        label: words.label,
        description: words.description,
        options: options.map(({ text }) => oneLine(text)),
        input: inputOf(control, options.length),
        is_required: !saysIt || words.isMarked || isDemanded,
        is_cut: isCut,
      },
    };
  });
  const questions = fields.map(({ question }) => question);
  if (JSON.stringify(questions).length > MOST_LETTERS) return { form: { is: "too_big" }, fields: [] };
  const docx = fields.flatMap(({ control }, position) => (takesOnlyWord(control) ? [position] : []));
  return { form: { ...about, questions, docx, frames, hidden_frames }, fields };
}
