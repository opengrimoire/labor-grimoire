import { childrenOf } from "./form/tree";

/** Letters without a shape. Some change the order of the words around them, so a label could look like another one. */
const UNSEEN = /[\u00AD\u061C\u200B-\u200F\u202A-\u202E\u2060-\u2069\uFEFF]/gu;

/** The words of a text in one line, without letters that nobody sees. */
export const oneLine = (text: string): string => text.replaceAll(UNSEEN, "").replaceAll(/\s+/gu, " ").trim();

/** Elements of a page that one text can have. A page with more is not one job. */
const MOST_NODES = 100_000;
/** How deep the elements can be. A browser stops at 512 when it reads a page, but a script can go deeper. */
const DEEPEST = 1_000;

/** They hold no text of the page, or a text that the person typed. */
const SILENT = new Set(
  [
    "SCRIPT STYLE NOSCRIPT TEMPLATE SVG CANVAS IFRAME OBJECT VIDEO AUDIO",
    "INPUT TEXTAREA SELECT DATALIST PROGRESS METER",
    "NAV FOOTER ASIDE",
  ].flatMap((names) => names.split(" ")),
);
const SILENT_ROLES = new Set([
  "navigation",
  "contentinfo",
  "complementary",
  "search",
  "textbox",
  "combobox",
  "listbox",
]);

/** They start on their own line in a page without styles. */
const BLOCKS = new Set(
  "ADDRESS ARTICLE BLOCKQUOTE DD DETAILS DIV DL DT FIELDSET FIGURE FORM HEADER HR LI MAIN PRE SECTION SUMMARY TABLE TR"
    .split(" ")
    .concat("P H1 H2 H3 H4 H5 H6 UL OL".split(" ")),
);
/** They have an empty line around them. */
const APART = new Set("P H1 H2 H3 H4 H5 H6 UL OL TABLE SECTION".split(" "));

/** The text as lines, with the space between them as a page has it. */
class Lines {
  readonly #lines: string[] = [];
  readonly #itemMark: string;
  #line = "";
  #mark = "";

  /** `itemMark` goes before each item of a list. */
  constructor(itemMark: string) {
    this.#itemMark = itemMark;
  }

  write(text: string): void {
    this.#line += text.replaceAll(/\s+/gu, " ");
  }

  /** Separates two cells of a row. */
  separate(): void {
    if (this.#line.trim() !== "") this.#line = `${this.#line.trimEnd()}\t`;
  }

  end(): void {
    const line = this.#line
      .replaceAll(/ *\t */gu, "\t")
      .replaceAll(/ {2,}/gu, " ")
      .trim();
    this.#line = "";
    if (line === "") return;
    this.#lines.push(this.#mark + line);
    this.#mark = "";
  }

  /** Starts an item of a list. */
  item(): void {
    this.end();
    this.#mark = this.#itemMark;
  }

  /** Leaves one empty line. */
  rest(): void {
    this.end();
    if (this.#lines.length > 0 && this.#lines.at(-1) !== "") this.#lines.push("");
  }

  text(): string {
    this.end();
    return this.#lines.join("\n").trim();
  }
}

/** A name of an element is in capitals in a page, but not inside a drawing. */
const nameOf = (element: Element): string => element.tagName.toUpperCase();

function isSilent(element: Element): boolean {
  if (SILENT.has(nameOf(element)) || SILENT_ROLES.has(element.getAttribute("role") ?? "")) return true;
  if (element.getAttribute("aria-hidden") === "true" || element.hasAttribute("hidden")) return true;
  // A button is an action, but a button that opens a part of the page is the title of that part.
  if (nameOf(element) === "BUTTON") return !element.hasAttribute("aria-expanded");
  const editable = element.getAttribute("contenteditable");
  return editable !== null && editable !== "false";
}

/** How an element takes part in the text. */
type Shape = "hidden" | "inline" | "block";

/** Tells how the browser draws an element. */
function drawn(element: Element): Shape {
  const style = getComputedStyle(element);
  if (style.display === "none" || style.opacity === "0") return "hidden";
  // Pages hide a text for screen readers in a box of one pixel.
  if (style.position === "absolute" && element.clientWidth <= 1 && element.clientHeight <= 1) {
    if (style.overflow !== "visible") return "hidden";
  }
  return style.display.startsWith("inline") || style.display === "contents" ? "inline" : "block";
}

/** Tells how a browser would draw an element without styles. */
const plain = (element: Element): Shape => (BLOCKS.has(nameOf(element)) ? "block" : "inline");

/** Tells which parts a text leaves out. */
type Skip = (part: Node) => boolean;
const NOTHING: Skip = () => false;
const ITEM = "- ";

function read(
  root: Element,
  shapeOf: (element: Element) => Shape,
  skip: Skip = NOTHING,
  itemMark = ITEM,
): string {
  const lines = new Lines(itemMark);
  let nodes = 0;
  const visit = (node: Node, depth: number, isShown: boolean): void => {
    nodes += 1;
    // A text without its end would look whole.
    if (nodes > MOST_NODES || depth > DEEPEST) throw new Error("the page is too big for one job");
    if (skip(node)) return;
    if (node instanceof Text) {
      if (isShown) lines.write(node.data);
      return;
    }
    if (!(node instanceof Element) || isSilent(node)) return;
    const name = nameOf(node);
    if (name === "BR") {
      lines.end();
      return;
    }
    const shape = shapeOf(node);
    if (shape === "hidden") return;
    const isCell = name === "TD" || name === "TH";
    const isApart = APART.has(name);
    if (isApart) lines.rest();
    else if (name === "LI") lines.item();
    else if (isCell) lines.separate();
    else if (shape === "block") lines.end();
    // A hidden element can have a child that the person sees.
    const isSeen = shapeOf === plain || getComputedStyle(node).visibility === "visible";
    for (const child of childrenOf(node)) visit(child, depth + 1, isSeen);
    if (isApart) lines.rest();
    else if (shape === "block" && !isCell) lines.end();
  };
  visit(root, 0, true);
  return lines.text();
}

/**
 * The text of a part of the page that a person sees, without its menus and without what somebody typed. Each item of a
 * list starts with a mark.
 */
export const drawnText = (root: Element): string => read(root, drawn);

/** The same text without the marks of a list, for the words of a form. It leaves out the parts that `skip` names. */
export const drawnWords = (root: Element, skip?: Skip): string => read(root, drawn, skip, "");

const MARKUP = /<\/?(?:p|div|ul|ol|li|br|h[1-6]|strong|b|span)\b[^>]*>/iu;

/** The text of HTML that a page has as data. Its scripts and pictures do nothing. Some pages write the marks twice. */
export function plainText(html: string): string {
  const once = read(new DOMParser().parseFromString(html, "text/html").body, plain);
  return MARKUP.test(once) ? read(new DOMParser().parseFromString(once, "text/html").body, plain) : once;
}
