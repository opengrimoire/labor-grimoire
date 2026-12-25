/** A note of the margin, in the order of the text. */
export interface Placed {
  /** The height of the words that it is about. */
  readonly at: number;
  readonly height: number;
}

/**
 * Gives the top of each note, so that every one is as near to its words as the others allow.
 *
 * @param level - The note that must be level with its words, because the person selected it.
 */
export function settle(notes: readonly Placed[], gap: number, level?: number): number[] {
  const tops: number[] = [];
  let free = 0;
  for (const { at, height } of notes) {
    const top = Math.max(at, free);
    tops.push(top);
    free = top + height + gap;
  }
  const chosen = level === undefined ? undefined : notes[level];
  if (level === undefined || !chosen) return tops;

  // The ones above make space, as far as the start of the margin.
  const above = notes.slice(0, level).reduce((sum, { height }) => sum + height + gap, 0);
  let next = Math.max(chosen.at, above);
  tops[level] = next;
  for (let index = level - 1; index >= 0; index -= 1) {
    next = Math.min(tops[index] ?? 0, next - gap - (notes[index]?.height ?? 0));
    tops[index] = next;
  }
  free = (tops[level] ?? 0) + chosen.height + gap;
  for (const [index, { at, height }] of notes.entries()) {
    if (index <= level) continue;
    const top = Math.max(at, free);
    tops[index] = top;
    free = top + height + gap;
  }
  return tops;
}
