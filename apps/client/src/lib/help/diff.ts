import type { TextPart } from "$lib/ui/parts";

const same = (one: string | undefined, other: string | undefined): boolean =>
  one?.toLowerCase() === other?.toLowerCase();

/** The old text, with a mark on the words that the new text does not have in the same order. */
export function wordsGone(before: string, after: string): TextPart[] {
  const old = before.match(/\S+\s*/gu) ?? [];
  const olds = old.map((word) => word.trimEnd());
  const news = after.match(/\S+/gu) ?? [];
  /** For each pair of positions, how many words both texts share from there on. */
  const shared = Array.from({ length: olds.length + 1 }, () => new Uint16Array(news.length + 1));
  const from = (one: number, other: number): number => shared[one]?.[other] ?? 0;
  for (let one = olds.length - 1; one >= 0; one -= 1) {
    const row = shared[one];
    if (!row) continue;
    for (let other = news.length - 1; other >= 0; other -= 1) {
      row[other] = same(olds[one], news[other])
        ? from(one + 1, other + 1) + 1
        : Math.max(from(one + 1, other), from(one, other + 1));
    }
  }
  const parts: { text: string; isMarked: boolean }[] = [];
  let other = 0;
  for (const [one, word] of old.entries()) {
    while (other < news.length && !same(olds[one], news[other]) && from(one, other + 1) === from(one, other))
      other += 1;
    const isMarked = !same(olds[one], news[other]);
    if (!isMarked) other += 1;
    const last = parts.at(-1);
    if (last?.isMarked === isMarked) last.text += word;
    else parts.push({ text: word, isMarked });
  }
  return parts;
}
