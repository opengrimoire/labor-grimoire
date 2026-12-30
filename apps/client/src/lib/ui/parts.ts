/** A piece of a text, with a mark or without one. */
export interface TextPart {
  readonly text: string;
  readonly isMarked: boolean;
}

/**
 * Cuts a text where its marks begin and end.
 *
 * @param places - Marks in units of UTF-16, in any order. What is outside the text does not count.
 */
export function partsOf(
  text: string,
  places: readonly { readonly start: number; readonly end: number }[],
): TextPart[] {
  const parts: TextPart[] = [];
  let at = 0;
  const cut = (end: number, isMarked: boolean): void => {
    if (end > at) parts.push({ text: text.slice(at, end), isMarked });
    at = Math.max(at, end);
  };
  for (const { start, end } of places.toSorted((one, other) => one.start - other.start)) {
    cut(Math.min(start, text.length), false);
    cut(Math.min(end, text.length), true);
  }
  cut(text.length, false);
  return parts;
}
