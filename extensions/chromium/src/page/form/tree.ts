/** Reads a property from the browser, because a form gives the name of a field first. */
function native<T extends object, K extends keyof T>(owner: T, key: K): (from: T) => T[K] {
  const property = Object.getOwnPropertyDescriptor(owner, key);
  if (!property?.get) throw new Error(`the browser has no ${String(key)}`);
  return (from) => property.get?.call(from) as T[K];
}

const shadowRootOf = native(Element.prototype, "shadowRoot");
const childNodesOf = native(Node.prototype, "childNodes");

/**
 * What the reader uses of a form or of the document. A field or a picture with one of these names replaces it, so
 * `<input name="matches">` could change what the reader sees.
 */
const USED = new Set(
  [
    "assignedSlot parentElement getRootNode matches closest contains compareDocumentPosition querySelector",
    "querySelectorAll getAttribute hasAttribute getBoundingClientRect checkVisibility tagName textContent",
    "ownerDocument defaultView nodeType offsetWidth offsetHeight",
    "clientWidth clientHeight scrollWidth scrollHeight scrollLeft scrollTop",
    "documentElement body baseURI scrollingElement getElementById",
  ].flatMap((names) => names.split(" ")),
);
const NAMED = "input, select, textarea, button, fieldset, output, object, img, embed, iframe, form";

/** Refuses a page where a name of the page stands in the place of something that the reader uses. */
export function refuseStolenNames(elements: readonly Element[]): void {
  for (const element of elements) {
    // The form itself can have a replaced method, but not the one of its kind.
    if (!Element.prototype.matches.call(element, NAMED)) continue;
    const names = ["name", "id"].map((key) => Element.prototype.getAttribute.call(element, key) ?? "");
    if (names.some((name) => USED.has(name))) throw new Error("a field has the name of a part of the page");
  }
}

/** The children that a person sees, which can be in the own tree of an element. */
export function childrenOf(element: Element): Iterable<Node> {
  const own = shadowRootOf(element);
  if (own) return own.childNodes;
  if (element instanceof HTMLSlotElement) {
    const given = element.assignedNodes();
    if (given.length > 0) return given;
  }
  return childNodesOf(element);
}

/** The element around another one, also from the own tree of an element to the page. */
export function parentOf(element: Element): Element | undefined {
  if (element.assignedSlot) return element.assignedSlot;
  if (element.parentElement) return element.parentElement;
  const root = element.getRootNode();
  // The element can be in the page around this one, which has another `ShadowRoot`.
  return root.nodeType === Node.DOCUMENT_FRAGMENT_NODE && "host" in root
    ? (root as ShadowRoot).host
    : undefined;
}

/** The elements around another one, from the nearest. */
export function* parentsOf(element: Element): Generator<Element> {
  for (let parent = parentOf(element); parent; parent = parentOf(parent)) yield parent;
}

/** The nearest element that fits, starting with the element itself. */
export function closest(element: Element, selector: string): Element | undefined {
  if (element.matches(selector)) return element;
  for (const parent of parentsOf(element)) if (parent.matches(selector)) return parent;
  return undefined;
}

/** The elements of the same tree that an attribute names. */
export function named(element: Element, attribute: string): Element[] {
  const root = element.getRootNode();
  if (!(root instanceof Document || root instanceof ShadowRoot)) return [];
  const ids = (element.getAttribute(attribute) ?? "").split(/\s+/u).filter((id) => id !== "");
  return ids.flatMap((id) => root.querySelector(`#${CSS.escape(id)}`) ?? []);
}
