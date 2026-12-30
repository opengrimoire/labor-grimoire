/** Space between a surface and its anchor, and between a surface and the edge of the window, in pixels. */
const GAP = 4;
const EDGE = 8;

/** The part of a rectangle that decides where a surface goes. */
export interface Box {
  readonly left: number;
  readonly top: number;
  readonly bottom: number;
}

export interface Size {
  readonly width: number;
  readonly height: number;
}

export interface Place {
  readonly left: number;
  readonly top: number;
  /** The surface scrolls when its content is higher. */
  readonly maxHeight: number;
}

/**
 * Finds the place of a surface below its anchor and inside the window.
 * It goes above the anchor when it does not fit below and there is more space above.
 *
 * @param anchor - The element that the surface belongs to.
 * @param surface - The size that the surface wants.
 * @param view - The size of the window.
 */
export function placeBeside(anchor: Box, surface: Size, view: Size): Place {
  const below = view.height - EDGE - (anchor.bottom + GAP);
  const above = anchor.top - GAP - EDGE;
  const isBelow = surface.height <= below || below >= above;
  const maxHeight = Math.max(0, Math.round(isBelow ? below : above));
  const height = Math.min(surface.height, maxHeight);
  return {
    left: Math.round(Math.max(EDGE, Math.min(anchor.left, view.width - EDGE - surface.width))),
    top: Math.round(isBelow ? anchor.bottom + GAP : anchor.top - GAP - height),
    maxHeight,
  };
}
