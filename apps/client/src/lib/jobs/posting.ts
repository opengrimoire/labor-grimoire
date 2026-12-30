import type { JobView } from "$lib/backend";

/** Something that words of the posting have: a requirement by its name, or a warning by its sign. */
export interface Mark {
  readonly kind: "requirement" | "warning";
  readonly id: string;
}

/** A mark as one word, for an attribute of the page. */
export const nameOf = ({ kind, id }: Mark): string => `${kind}:${id}`;

/** Words of the posting that have the same marks. */
export interface Span {
  readonly text: string;
  readonly marks: readonly Mark[];
}

/** One line of the posting. */
export interface PostingLine {
  /** Where it starts in the whole text, as JavaScript counts. */
  readonly start: number;
  readonly spans: readonly Span[];
  /** The marks that begin here. Their notes stand beside this line. */
  readonly begins: readonly Mark[];
}

/** Divides a posting into its lines. */
export function linesOf(pieces: JobView["pieces"]): PostingLine[] {
  const lines: { start: number; spans: Span[]; begins: Mark[] }[] = [{ start: 0, spans: [], begins: [] }];
  const known = new Set<string>();
  let at = 0;
  for (const { text, requirements, warnings } of pieces) {
    const marks = [
      ...requirements.map((id): Mark => ({ kind: "requirement", id })),
      ...warnings.map((id): Mark => ({ kind: "warning", id })),
    ];
    for (const [index, part] of text.split("\n").entries()) {
      if (index > 0) {
        at += 1;
        lines.push({ start: at, spans: [], begins: [] });
      }
      const line = lines.at(-1);
      if (!line || part === "") continue;
      line.spans.push({ text: part, marks });
      for (const mark of marks) {
        if (known.has(nameOf(mark))) continue;
        known.add(nameOf(mark));
        line.begins.push(mark);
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
