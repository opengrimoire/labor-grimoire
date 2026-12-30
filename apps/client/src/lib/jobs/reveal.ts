/** Brings an element into view by moving only the area that scrolls, when it is not in view already. */
export function reveal(element: Element, area: Element): void {
  const at = element.getBoundingClientRect();
  const view = area.getBoundingClientRect();
  if (at.top >= view.top && at.bottom <= view.bottom) return;
  area.scrollTop += at.top - view.top - view.height / 3;
}

/** Brings an element into view as {@link reveal} does, with the smallest movement. */
export function uncover(element: Element, area: Element): void {
  const at = element.getBoundingClientRect();
  const view = area.getBoundingClientRect();
  if (at.top < view.top) area.scrollTop += at.top - view.top;
  else if (at.bottom > view.bottom) area.scrollTop += at.bottom - view.bottom;
}
