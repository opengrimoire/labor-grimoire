import type { Attachment } from "svelte/attachments";
import { nearest, placeAt, type Point } from "./places";

/** Way of the pointer after which a press is a movement and not a click, in pixels. */
const THRESHOLD = 5;
/** Distance to the edge of the window where the page starts to scroll, in pixels. */
const EDGE = 48;
/** Fastest scroll in one frame, in pixels. */
const FASTEST = 14;

/** A line that is on its way. */
interface Flight {
  readonly item: HTMLElement;
  /** Lists of the same kind of thing. The others do not take the line. */
  readonly lists: readonly HTMLElement[];
  readonly scroller: Element;
  point: Point;
  target: { list: HTMLElement; to: number } | undefined;
  frame: number;
}

const itemsOf = (list: HTMLElement): HTMLElement[] => [
  ...list.querySelectorAll<HTMLElement>(":scope > [data-item]"),
];

/** Marks where the line would go: beside a line, or in an empty list. */
function mark(root: HTMLElement, { target, item }: Flight): void {
  for (const marked of root.querySelectorAll("[data-drop]")) marked.removeAttribute("data-drop");
  if (!target) return;
  const others = itemsOf(target.list).filter((other) => other !== item);
  const next = others[target.to];
  if (next) next.dataset["drop"] = "before";
  else if (others.length > 0) others.at(-1)?.setAttribute("data-drop", "after");
  else target.list.dataset["drop"] = "inside";
}

function aim(flight: Flight): void {
  const lists = flight.lists.map((list) => ({ list, box: list.getBoundingClientRect() }));
  const list = nearest(flight.point, lists)?.list;
  if (!list) return;
  const others = itemsOf(list).filter((other) => other !== flight.item);
  flight.target = {
    list,
    to: placeAt(
      flight.point,
      others.map((other) => other.getBoundingClientRect()),
    ),
  };
}

/** The element that scrolls around the page. */
function scrollerOf(root: HTMLElement): Element {
  for (let parent = root.parentElement; parent; parent = parent.parentElement) {
    if (/auto|scroll/u.test(getComputedStyle(parent).overflowY)) return parent;
  }
  return document.documentElement;
}

/**
 * Lets the pointer move lines. A list has `data-list` with its name and `data-takes` with the kind of its lines, a
 * line has `data-item` with its name, and the part that the pointer holds has `data-handle`.
 *
 * It does not use the drag and drop of the browser, which has no keyboard, no touch and its own picture of the line.
 *
 * @param drop - Gets the line, the list and the position in it, which counts without the line.
 */
export function drag(drop: (item: string, list: string, to: number) => void): Attachment<HTMLElement> {
  return (root) => {
    let flight: Flight | undefined;
    let press: AbortController | undefined;

    const end = (): void => {
      press?.abort();
      press = undefined;
      if (!flight) return;
      cancelAnimationFrame(flight.frame);
      flight.item.removeAttribute("data-dragged");
      mark(root, { ...flight, target: undefined });
      document.documentElement.removeAttribute("data-dragging");
      flight = undefined;
    };

    const follow = (): void => {
      if (!flight) return;
      const { top, bottom } = flight.scroller.getBoundingClientRect();
      const { y } = flight.point;
      const near = Math.max(0, y - bottom + EDGE) - Math.max(0, top + EDGE - y);
      flight.scroller.scrollTop += Math.sign(near) * Math.min(Math.abs(near) / 3, FASTEST);
      aim(flight);
      mark(root, flight);
      flight.frame = requestAnimationFrame(follow);
    };

    const start = (item: HTMLElement, point: Point): void => {
      const takes = item.closest<HTMLElement>("[data-list]")?.dataset["takes"];
      const lists = [...root.querySelectorAll<HTMLElement>("[data-list]")];
      flight = {
        item,
        lists: lists.filter((list) => list.dataset["takes"] === takes),
        scroller: scrollerOf(root),
        point,
        target: undefined,
        frame: 0,
      };
      item.dataset["dragged"] = "";
      document.documentElement.dataset["dragging"] = "";
      follow();
    };

    const onpointerdown = (event: PointerEvent): void => {
      const { target, button, pointerId, clientX, clientY } = event;
      if (button !== 0 || !(target instanceof Element)) return;
      const handle = target.closest<HTMLElement>("[data-handle]");
      const item = handle?.closest<HTMLElement>("[data-item]");
      if (!handle || !item) return;
      end();
      press = new AbortController();
      const { signal } = press;
      const isSame = (other: PointerEvent): boolean => other.pointerId === pointerId;
      window.addEventListener(
        "pointermove",
        (move) => {
          if (!isSame(move)) return;
          const point = { x: move.clientX, y: move.clientY };
          if (flight) flight.point = point;
          else if (Math.hypot(point.x - clientX, point.y - clientY) > THRESHOLD) start(item, point);
        },
        { signal },
      );
      window.addEventListener(
        "pointerup",
        (up) => {
          if (!isSame(up)) return;
          const landed = flight;
          const target = landed?.target;
          const name = landed?.item.dataset["item"];
          const list = target?.list.dataset["list"];
          end();
          if (!landed) return;
          // The press was a movement, so the button under it does not open its menu.
          const stop = new AbortController();
          window.addEventListener(
            "click",
            (click) => {
              click.preventDefault();
              click.stopPropagation();
            },
            { capture: true, signal: stop.signal },
          );
          setTimeout(() => {
            stop.abort();
          });
          if (target && name !== undefined && list !== undefined) drop(name, list, target.to);
        },
        { signal },
      );
      window.addEventListener("pointercancel", end, { signal });
      window.addEventListener("blur", end, { signal });
      window.addEventListener(
        "keydown",
        (key) => {
          if (key.key !== "Escape" || !flight) return;
          key.preventDefault();
          key.stopPropagation();
          end();
        },
        { capture: true, signal },
      );
    };

    root.addEventListener("pointerdown", onpointerdown);
    return () => {
      root.removeEventListener("pointerdown", onpointerdown);
      end();
    };
  };
}
