import { parentOf } from "./tree";

/** The smallest side of something that a person can see and use, in pixels. */
const SMALLEST = 2;
/** Something fainter than this cannot be seen. */
const FAINTEST = 0.1;

interface Area {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

const isSmall = ({ left, top, right, bottom }: Area): boolean =>
  right - left < SMALLEST || bottom - top < SMALLEST;

/** Tells whether the style cuts everything away, as pages do with a text for screen readers. */
function isCutAway(style: CSSStyleDeclaration): boolean {
  const inset = /^inset\(([\d.]+)%/u.exec(style.clipPath)?.[1];
  if (inset !== undefined && Number(inset) >= 50) return true;
  if (/^(?:circle|ellipse)\(0(?:px|%)?[ )]/u.test(style.clipPath)) return true;
  const sides = /^rect\(([-\d.]+)px, ([-\d.]+)px, ([-\d.]+)px, ([-\d.]+)px\)$/u.exec(
    style.getPropertyValue("clip"),
  );
  if (!sides) return false;
  const [top = 0, right = 0, bottom = 0, left = 0] = sides.slice(1).map(Number);
  return right - left < SMALLEST || bottom - top < SMALLEST;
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
  if (style.overflowX === "visible" && style.overflowY === "visible") return area;
  const box = holder.getBoundingClientRect();
  const scrolls = [style.overflowX, style.overflowY].some((one) => one === "auto" || one === "scroll");
  if (scrolls) return isWithinReach(area, holder, box, style) ? box : undefined;
  return {
    left: Math.max(area.left, box.left),
    top: Math.max(area.top, box.top),
    right: Math.min(area.right, box.right),
    bottom: Math.min(area.bottom, box.bottom),
  };
}

/**
 * Tells whether a person can see an element, perhaps after they scroll to it. A page can hide a field in many ways,
 * and a hidden field must never get an answer. Something that another element covers counts as seen.
 */
export function isSeen(element: Element): boolean {
  if (!element.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
  let area: Area = element.getBoundingClientRect();
  let opacity = 1;
  let position = "static";
  for (let part: Element | undefined = element; part; part = parentOf(part)) {
    const style = getComputedStyle(part);
    opacity *= Number(style.opacity);
    if (opacity < FAINTEST || isCutAway(style)) return false;
    if (part === document.body || part === document.documentElement) continue;
    // An element that has its own place is not cut by the ones that it does not take its place from.
    const isFree = position === "fixed" || (position === "absolute" && style.position === "static");
    if (part !== element && !isFree) {
      const rest = within(area, part, style);
      if (!rest) return false;
      area = rest;
    }
    if (isSmall(area)) return false;
    if (!isFree) ({ position } = style);
  }
  if (position === "fixed") {
    return area.right > 0 && area.bottom > 0 && area.left < innerWidth && area.top < innerHeight;
  }
  const page = document.scrollingElement ?? document.documentElement;
  return isWithinReach(area, page, { left: 0, top: 0, right: 0, bottom: 0 }, getComputedStyle(page));
}
