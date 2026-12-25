/** One of several values that the person can choose. */
export interface Option<T extends string> {
  readonly value: T;
  readonly label: string;
  /** What the closed field shows, when the label is too long for it. */
  readonly short?: string;
}

/** Time in which typed letters belong to one word, in milliseconds. */
const WORD_TIME = 600;

/**
 * Returns the position that a key moves to in a vertical list, or none if the key does not move.
 *
 * @param wraps - Whether the list goes from its end to its start.
 */
export function move(key: string, from: number, count: number, wraps = true): number | undefined {
  if (count === 0) return undefined;
  if (key === "ArrowUp") return from > 0 ? from - 1 : wraps ? count - 1 : 0;
  if (key === "ArrowDown") return from < count - 1 ? from + 1 : wraps ? 0 : count - 1;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return undefined;
}

/** Makes a text comparable: without capitals and without accents. */
export function fold(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}

/** Finds an item by its first letters. It remembers the letters of the last moment. */
export class FirstLetters {
  #typed = "";
  #last = -Infinity;

  /** Tells whether a key is a letter of a word. A space counts only inside a word. */
  accepts(event: KeyboardEvent): boolean {
    if (event.ctrlKey || event.metaKey || event.altKey || event.key.length !== 1) return false;
    return event.key !== " " || (this.#typed !== "" && event.timeStamp - this.#last < WORD_TIME);
  }

  /** Returns the position of the next label that starts with the typed letters. */
  find(event: KeyboardEvent, labels: readonly string[], from: number): number | undefined {
    if (event.timeStamp - this.#last >= WORD_TIME) this.#typed = "";
    this.#last = event.timeStamp;
    this.#typed += fold(event.key);
    // The same letter again goes to the next label with it.
    const repeats = Array.from(this.#typed).every((letter) => letter === this.#typed[0]);
    const word = repeats ? (this.#typed[0] ?? "") : this.#typed;
    const start = repeats ? from + 1 : Math.max(from, 0);
    const order = labels.map((_, index) => (start + index) % labels.length);
    return order.find((index) => fold(labels[index] ?? "").startsWith(word));
  }
}
