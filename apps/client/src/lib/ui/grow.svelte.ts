import type { Attachment } from "svelte/attachments";

/**
 * Makes a text field as high as its text. It follows the text and the width.
 *
 * @param text - Reads the text, so that a change from outside counts too.
 */
export function grow(text: () => string): Attachment<HTMLTextAreaElement> {
  return (field) => {
    const fit = (): void => {
      field.style.height = "auto";
      field.style.height = `${String(field.scrollHeight + field.offsetHeight - field.clientHeight)}px`;
    };
    $effect(() => {
      text();
      fit();
    });
    let width = field.clientWidth;
    const sizes = new ResizeObserver(() => {
      if (field.clientWidth === width) return;
      width = field.clientWidth;
      fit();
    });
    sizes.observe(field);
    return () => {
      sizes.disconnect();
    };
  };
}
