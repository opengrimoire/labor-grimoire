/** Brings an element into view by moving only the area that scrolls, when it is not in view already. */
export function reveal(element: Element, area: Element): void {
  const at = element.getBoundingClientRect();
  const view = area.getBoundingClientRect();
  if (at.top >= view.top && at.bottom <= view.bottom) return;
  area.scrollTop += at.top - view.top - view.height / 3;
}
