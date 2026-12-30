import type { CvPage } from "$lib/backend";

/** Space around the letters of a marked line, in points of the page. */
const ROOM = 1.5;

/** A part of a page as the styles of its element, so that it follows the size of the page. */
export interface Box {
  readonly left: string;
  readonly top: string;
  readonly width: string;
  readonly height: string;
}

/** Where something of the profile is on one page. */
export interface Spot {
  readonly id: string;
  /** One for each line of text. */
  readonly boxes: readonly Box[];
  /** The page has its start. The rest of a text can be on the next page. */
  readonly isStart: boolean;
}

const percent = (part: number, whole: number): string => `${String((part / whole) * 100)}%`;

/** Finds what the person can select on each page, in the order of reading. */
export function spotsOn(pages: readonly CvPage[]): readonly (readonly Spot[])[] {
  const seen = new Set<string>();
  return pages.map(({ width, height, places }) =>
    places.map(({ source, areas }) => {
      const isStart = !seen.has(source);
      seen.add(source);
      const boxes = areas.map((area) => ({
        left: percent(area.x - ROOM, width),
        top: percent(area.y - ROOM, height),
        width: percent(area.width + 2 * ROOM, width),
        height: percent(area.height + 2 * ROOM, height),
      }));
      return { id: source, boxes, isStart };
    }),
  );
}
