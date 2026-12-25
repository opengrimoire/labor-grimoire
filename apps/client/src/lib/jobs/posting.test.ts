import { describe, expect, it } from "vitest";
import { linesOf } from "./posting";

const PIECES = [
  { text: "🍳 Cocinera\n\nRequisitos:\n- ", requirements: [] },
  { text: "2 años en cocina\ny ", requirements: ["q1"] },
  { text: "repostería", requirements: ["q1", "q2"] },
  { text: "\n", requirements: [] },
];
const TEXT = PIECES.map(({ text }) => text).join("");

describe("linesOf", () => {
  it("gives each line the place where it starts in the whole text", () => {
    const lines = linesOf(PIECES);
    expect(lines.map(({ spans }) => spans.map(({ text }) => text).join(""))).toEqual(TEXT.split("\n"));
    for (const { start, spans } of lines) {
      const text = spans.map((span) => span.text).join("");
      expect(TEXT.slice(start, start + text.length)).toBe(text);
      expect(start === 0 || TEXT[start - 1] === "\n").toBe(true);
    }
  });

  it("puts a requirement beside the line where it begins, and only there", () => {
    expect(linesOf(PIECES).map(({ begins }) => begins)).toEqual([[], [], [], ["q1"], ["q2"], []]);
  });
});
