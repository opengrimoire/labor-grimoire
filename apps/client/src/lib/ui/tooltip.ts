import type { Attachment } from "svelte/attachments";
import { float } from "./float";
import { openLayer } from "./layers";

/** Time that the pointer rests on an element before its name appears, in milliseconds. */
const HOVER_DELAY = 400;

let lastId = 0;

/**
 * Shows a short text beside an element, for the pointer and for the keyboard.
 *
 * @param name - What a screen reader already reads for the element, when the text says more than that.
 */
export function tooltip(text: string, name = text): Attachment<HTMLElement> {
  return (anchor) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let close: (() => void) | undefined;

    const show = (): void => {
      clearTimeout(timer);
      if (close) return;
      const note = document.createElement("div");
      note.id = `tooltip-${String(++lastId)}`;
      note.role = "tooltip";
      note.className =
        "pointer-events-none max-w-[min(18rem,calc(100vw-1rem))] rounded-control bg-tip px-2.5 py-1.5 text-note font-medium whitespace-pre-line text-on-tip shadow-float";
      note.textContent = text;
      anchor.after(note);
      // An icon button already has this text as its name, so it is not read twice.
      const describes = anchor.getAttribute("aria-label") !== name;
      if (describes) anchor.setAttribute("aria-describedby", note.id);
      const stop = float(note, anchor);
      const leave = openLayer({ elements: [anchor], closesOutside: true, close: () => close?.() });
      close = () => {
        close = undefined;
        leave();
        stop();
        note.remove();
        if (describes) anchor.removeAttribute("aria-describedby");
      };
    };
    const hide = (): void => {
      clearTimeout(timer);
      close?.();
    };

    const listeners = new AbortController();
    const { signal } = listeners;
    anchor.addEventListener(
      "pointerenter",
      ({ pointerType }) => {
        if (pointerType !== "touch") timer = setTimeout(show, HOVER_DELAY);
      },
      { signal },
    );
    anchor.addEventListener("pointerleave", hide, { signal });
    anchor.addEventListener("pointerdown", hide, { signal });
    anchor.addEventListener(
      "focus",
      () => {
        if (anchor.matches(":focus-visible")) show();
      },
      { signal },
    );
    anchor.addEventListener("blur", hide, { signal });
    return () => {
      listeners.abort();
      hide();
    };
  };
}
