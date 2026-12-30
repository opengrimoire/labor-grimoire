import { placeBeside } from "./place";

/** Shows an element above the page, beside its anchor and inside the window. Returns how to stop. */
export function float(element: HTMLElement, anchor: Element): () => void {
  element.popover = "manual";
  element.showPopover();
  element.style.margin = "0";

  const place = (): void => {
    const beside = anchor.getBoundingClientRect();
    // The height that the content wants, also while the surface is smaller and scrolls.
    const height = element.scrollHeight + element.offsetHeight - element.clientHeight;
    const { clientWidth, clientHeight } = document.documentElement;
    const { left, top, maxHeight } = placeBeside(
      beside,
      { width: element.offsetWidth, height },
      { width: clientWidth, height: clientHeight },
    );
    element.style.inset = `${String(top)}px auto auto ${String(left)}px`;
    element.style.maxHeight = `${String(maxHeight)}px`;
    element.style.setProperty("--anchor-width", `${String(beside.width)}px`);
  };

  const listeners = new AbortController();
  const { signal } = listeners;
  window.addEventListener("resize", place, { signal });
  window.addEventListener("scroll", place, { signal, capture: true, passive: true });
  const sizes = new ResizeObserver(place);
  sizes.observe(anchor);
  sizes.observe(element);
  place();
  return () => {
    listeners.abort();
    sizes.disconnect();
  };
}
