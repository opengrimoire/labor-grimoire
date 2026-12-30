import { parentOf, parentsOf } from "./tree";

/** The smallest side of something that a person can see and use, in pixels. */
const SMALLEST = 2;
/** The smallest side of a hole through which a person can read and use something that is larger. */
const SMALLEST_HOLE = 8;
/** Something fainter than this cannot be seen. */
const FAINTEST = 0.1;
/** What shows another page. */
const FRAMES = "iframe, frame, object, embed";

interface Area {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

const isSmall = ({ left, top, right, bottom }: Area, side: number): boolean =>
  right - left < side || bottom - top < side;

/** The style of an element, which can be in the page around this one. */
const styleOf = (element: Element): CSSStyleDeclaration =>
  (element.ownerDocument.defaultView ?? window).getComputedStyle(element);

/** The part of an area that a hole shows, or nothing when it is too small to use. */
function through(area: Area, hole: Area): Area | undefined {
  const rest = {
    left: Math.max(area.left, hole.left),
    top: Math.max(area.top, hole.top),
    right: Math.min(area.right, hole.right),
    bottom: Math.min(area.bottom, hole.bottom),
  };
  const isCut =
    rest.left > area.left || rest.top > area.top || rest.right < area.right || rest.bottom < area.bottom;
  if (!isCut) return area;
  return isSmall(rest, SMALLEST_HOLE) ? undefined : rest;
}

/** The size of a length of the page on the screen, or nothing when it is not a plain length. */
function lengthOf(words: string, whole: number, scale: number): number | undefined {
  const [, size, unit] = /^(-?[\d.]+(?:e-?\d+)?)(px|%)$/u.exec(words) ?? [];
  if (size === undefined) return undefined;
  return unit === "%" ? (Number(size) * whole) / 100 : Number(size) * scale;
}

/**
 * The part of an element that its own style leaves, or nothing when the style has a shape that the extension does not
 * measure. Pages cut a text away like this to leave it only for screen readers.
 */
function holeOf(element: Element, style: CSSStyleDeclaration): Area | undefined {
  const box = element.getBoundingClientRect();
  const isHtml = "offsetWidth" in element && "offsetHeight" in element;
  const [wide, high] = isHtml ? [Number(element.offsetWidth), Number(element.offsetHeight)] : [0, 0];
  const across = wide > 0 ? box.width / wide : 1;
  const down = high > 0 ? box.height / high : 1;
  let hole: Area = { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity };
  if (style.clipPath !== "none") {
    const sides = /^inset\(([^()]*?)(?: round [^()]*)?\)$/u.exec(style.clipPath)?.[1]?.split(" ");
    if (!sides) return undefined;
    const [first = "", second = first, third = first, fourth = second] = sides;
    const top = lengthOf(first, box.height, down);
    const right = lengthOf(second, box.width, across);
    const bottom = lengthOf(third, box.height, down);
    const left = lengthOf(fourth, box.width, across);
    if (top === undefined || right === undefined || bottom === undefined || left === undefined) {
      return undefined;
    }
    hole = {
      left: box.left + left,
      top: box.top + top,
      right: box.right - right,
      bottom: box.bottom - bottom,
    };
  }
  const old = style.getPropertyValue("clip");
  if (old === "auto" || old === "") return hole;
  const sides = /^rect\(([^()]*)\)$/u.exec(old)?.[1]?.split(", ");
  if (!sides) return undefined;
  const [top = "", right = "", bottom = "", left = ""] = sides;
  const at = (words: string, start: number, scale: number, open: number): number =>
    words === "auto" ? open : start + (lengthOf(words, 0, scale) ?? NaN);
  const cut = {
    left: Math.max(hole.left, at(left, box.left, across, -Infinity)),
    top: Math.max(hole.top, at(top, box.top, down, -Infinity)),
    right: Math.min(hole.right, at(right, box.left, across, Infinity)),
    bottom: Math.min(hole.bottom, at(bottom, box.top, down, Infinity)),
  };
  return Object.values(cut).some((side) => Number.isNaN(side)) ? undefined : cut;
}

/** How much of an element its filters leave to see, from 0 to 1. A filter that can hide the words leaves nothing. */
function leftByFilters(filter: string): number {
  if (filter === "none") return 1;
  let left = 1;
  const rest = filter
    .replaceAll(/drop-shadow\((?:[^()]|\([^()]*\))*\)/gu, "")
    .replaceAll(/([a-z-]+)\((-?[\d.]+)(%|px|deg)?\)/gu, (_, name: string, size: string, unit?: string) => {
      const value = unit === "%" ? Number(size) / 100 : Number(size);
      if (name === "opacity") left *= value;
      const isClear =
        ["opacity", "hue-rotate", "grayscale", "sepia", "saturate"].includes(name) ||
        (name === "invert" && Math.abs(value - 0.5) >= 0.25) ||
        ((name === "brightness" || name === "contrast") && value >= 0.5 && value <= 2) ||
        (name === "blur" && value < 1);
      return isClear ? "" : name;
    });
  return rest.trim() === "" ? left : 0;
}

const hasMask = (style: CSSStyleDeclaration): boolean =>
  ["mask-image", "-webkit-mask-box-image-source"].some(
    (name) => !["none", ""].includes(style.getPropertyValue(name)),
  );

/** Tells whether an element shows its back, and the page hides the back. */
function isTurnedAway(element: Element, style: CSSStyleDeclaration): boolean {
  if (style.backfaceVisibility !== "hidden") return false;
  let matrix = new DOMMatrix();
  const turn = ({ rotate, transform }: CSSStyleDeclaration): boolean => {
    matrix = new DOMMatrix(transform).multiply(matrix);
    // A turn around another axis than the one of the screen has the axis before the angle.
    return rotate.includes(" ");
  };
  if (turn(style)) return true;
  for (const parent of parentsOf(element)) {
    const around = styleOf(parent);
    if (around.transformStyle !== "preserve-3d") break;
    if (turn(around)) return true;
  }
  return matrix.m33 <= 0;
}

const cutsLikeABox = ({ contain, contentVisibility }: CSSStyleDeclaration): boolean =>
  /paint|content|strict/u.test(contain) || contentVisibility === "auto";

/** Tells whether everything inside takes its place from this element, also what has a fixed place. */
function holdsAll(style: CSSStyleDeclaration): boolean {
  const moves = ["transform", "translate", "rotate", "scale", "perspective", "filter", "backdrop-filter"];
  const willMove = style.willChange.split(", ");
  return (
    cutsLikeABox(style) ||
    style.contain.includes("layout") ||
    moves.some((name) => !["none", ""].includes(style.getPropertyValue(name)) || willMove.includes(name))
  );
}

/** Tells whether scrolling can bring an area into an element. */
function isWithinReach(area: Area, holder: Element, box: Area, style: CSSStyleDeclaration): boolean {
  const left = area.left - box.left + holder.scrollLeft;
  const right = area.right - box.left + holder.scrollLeft;
  const top = area.top - box.top + holder.scrollTop;
  const bottom = area.bottom - box.top + holder.scrollTop;
  // A page that is written from right to left scrolls to the left of its start.
  const start = style.direction === "rtl" ? holder.clientWidth - holder.scrollWidth : 0;
  return (
    right - start >= SMALLEST &&
    bottom >= SMALLEST &&
    left <= start + holder.scrollWidth - SMALLEST &&
    top <= holder.scrollHeight - SMALLEST
  );
}

/** The part of an area that an element does not cut away. An element that scrolls can show all of it. */
function within(area: Area, holder: Element, style: CSSStyleDeclaration): Area | undefined {
  const isOpen = style.overflowX === "visible" && style.overflowY === "visible";
  if (isOpen && !cutsLikeABox(style)) return area;
  const box = holder.getBoundingClientRect();
  const scrolls = [style.overflowX, style.overflowY].some((one) => one === "auto" || one === "scroll");
  if (!scrolls) return through(area, box);
  return isWithinReach(area, holder, box, style) && !isSmall(box, SMALLEST_HOLE) ? box : undefined;
}

/**
 * Tells whether a person can see an element, perhaps after they scroll to it. A page can hide a field in many ways,
 * and a hidden field must never get an answer, so a style that the extension cannot measure counts as hidden.
 * Something that another element covers, or that has the color of the page, counts as seen.
 */
export function isSeen(element: Element): boolean {
  if (!element.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
  const { body, documentElement, scrollingElement, defaultView } = element.ownerDocument;
  let area: Area = element.getBoundingClientRect();
  if (isSmall(area, element.matches(FRAMES) ? SMALLEST_HOLE : SMALLEST)) return false;
  let opacity = 1;
  let position = "static";
  for (let part: Element | undefined = element; part; part = parentOf(part)) {
    const style = styleOf(part);
    opacity *= Number(style.opacity) * leftByFilters(style.filter);
    if (opacity < FAINTEST || hasMask(style) || isTurnedAway(part, style)) return false;
    // This cuts everything inside, wherever that takes its place from.
    const hole = holeOf(part, style);
    const shown = hole && through(area, hole);
    if (!shown) return false;
    area = shown;
    if (part === body || part === documentElement) continue;
    // An element that has its own place is not cut by the ones that it does not take its place from.
    const isFree =
      !holdsAll(style) && (position === "fixed" || (position === "absolute" && style.position === "static"));
    if (part !== element && !isFree) {
      const rest = within(area, part, style);
      if (!rest) return false;
      area = rest;
    }
    if (part === element || !isFree) ({ position } = style);
  }
  if (position === "fixed") {
    const { innerWidth, innerHeight } = defaultView ?? window;
    return area.right > 0 && area.bottom > 0 && area.left < innerWidth && area.top < innerHeight;
  }
  const page = scrollingElement ?? documentElement;
  return isWithinReach(area, page, { left: 0, top: 0, right: 0, bottom: 0 }, styleOf(page));
}

/**
 * Tells whether a person can see this page inside the pages around it. The browser does not say it when the page
 * around is of another site.
 */
export function isPageSeen(): boolean {
  for (let view: Window = window; view.frameElement; view = view.parent) {
    if (!isSeen(view.frameElement)) return false;
  }
  return true;
}

/** Tells whether this page is inside one of another site. */
export function isInside(): boolean {
  let view: Window = window;
  while (view.frameElement) view = view.parent;
  return view !== view.parent;
}
