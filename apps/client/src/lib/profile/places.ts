/** Where things of the profile stand, and where they go when the person moves them. */

/** Lines that stand together on the page, such as the ones of a job. */
export interface Group {
  /** The entry that they belong to, or `null` for the facts of the person. */
  readonly entry: string | null;
  readonly ids: readonly string[];
}

/**
 * Returns the position in the whole list for a thing that goes to a position of its group.
 *
 * The page shows the skills apart from the languages, and the profile has all of them in one list. Both positions
 * count without the thing that moves, as the core does.
 */
export function placeInAll(
  all: readonly string[],
  group: readonly string[],
  to: number,
  moved?: string,
): number {
  const others = all.filter((id) => id !== moved);
  const mates = group.filter((id) => id !== moved);
  const next = mates[to];
  if (next !== undefined) return others.indexOf(next);
  const last = mates.at(-1);
  return last === undefined ? others.length : others.indexOf(last) + 1;
}

/** Returns where a line goes with one step up or down. At the end of its group it goes to the next one. */
export function step(
  groups: readonly Group[],
  id: string,
  by: -1 | 1,
): { entry: string | null; to: number } | undefined {
  const at = groups.findIndex((group) => group.ids.includes(id));
  const group = groups[at];
  if (!group) return undefined;
  const to = group.ids.indexOf(id) + by;
  if (to >= 0 && to < group.ids.length) return { entry: group.entry, to };
  const other = groups[at + by];
  return other && { entry: other.entry, to: by === 1 ? 0 : other.ids.length };
}

export interface Point {
  readonly x: number;
  readonly y: number;
}

/** A rectangle on the screen. */
export interface Box {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/** Returns how many boxes stand before a point. They can stand in one column or in rows. */
export function placeAt({ x, y }: Point, boxes: readonly Box[]): number {
  const isInRows = boxes.some((box, index) => {
    const next = boxes[index + 1];
    return next !== undefined && next.top < box.bottom && next.left >= box.right;
  });
  return boxes.filter(({ left, top, right, bottom }) => {
    if (!isInRows) return (top + bottom) / 2 < y;
    return bottom < y || (top <= y && (left + right) / 2 < x);
  }).length;
}

/** Returns the box that is nearest to a point. */
export function nearest<T extends { readonly box: Box }>(
  { x, y }: Point,
  things: readonly T[],
): T | undefined {
  const distance = ({ box }: T): number =>
    Math.hypot(Math.max(box.left - x, 0, x - box.right), Math.max(box.top - y, 0, y - box.bottom));
  return things.reduce<T | undefined>(
    (best, thing) => (best && distance(best) <= distance(thing) ? best : thing),
    undefined,
  );
}
