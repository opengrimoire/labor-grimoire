import type { JobView } from "$lib/backend";

/** Words of the posting that belong to the same requirements. */
export interface Span {
  readonly text: string;
  readonly requirements: readonly string[];
}

/** One line of the posting. */
export interface PostingLine {
  /** Where it starts in the whole text, as JavaScript counts. */
  readonly start: number;
  readonly spans: readonly Span[];
  /** The requirements that begin here. Their notes stand beside this line. */
  readonly begins: readonly string[];
}

/** Divides a posting into its lines. */
export function linesOf(pieces: JobView["pieces"]): PostingLine[] {
  const lines: { start: number; spans: Span[]; begins: string[] }[] = [{ start: 0, spans: [], begins: [] }];
  const known = new Set<string>();
  let at = 0;
  for (const { text, requirements } of pieces) {
    for (const [index, part] of text.split("\n").entries()) {
      if (index > 0) {
        at += 1;
        lines.push({ start: at, spans: [], begins: [] });
      }
      const line = lines.at(-1);
      if (!line || part === "") continue;
      line.spans.push({ text: part, requirements });
      for (const requirement of requirements) {
        if (known.has(requirement)) continue;
        known.add(requirement);
        line.begins.push(requirement);
      }
      at += part.length;
    }
  }
  return lines;
}

/** A part of the posting, as JavaScript counts. */
export interface Part {
  readonly start: number;
  readonly end: number;
}

/**
 * Finds which part of the posting is selected. Notes stand between the lines of the page, so only the lines count.
 *
 * @param root - The element with the lines. Each one has its start in `data-start`.
 */
export function selectedPart(range: Range, root: Element): Part | undefined {
  let start: number | undefined;
  let end = 0;
  for (const line of root.querySelectorAll<HTMLElement>("[data-start]")) {
    if (!range.intersectsNode(line)) continue;
    const from = Number(line.dataset["start"]);
    const whole = document.createRange();
    whole.selectNodeContents(line);
    const lettersBefore = (node: Node, offset: number): number => {
      const side = whole.comparePoint(node, offset);
      if (side !== 0) return side < 0 ? 0 : whole.toString().length;
      const before = whole.cloneRange();
      before.setEnd(node, offset);
      return before.toString().length;
    };
    const first = lettersBefore(range.startContainer, range.startOffset);
    const last = lettersBefore(range.endContainer, range.endOffset);
    if (first === last) continue;
    start ??= from + first;
    end = from + last;
  }
  return start === undefined ? undefined : { start, end };
}
