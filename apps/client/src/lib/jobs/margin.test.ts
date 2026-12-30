import { describe, expect, it } from "vitest";
import { settle, type Placed } from "./margin";

const notes = (...places: readonly (readonly [number, number])[]): Placed[] =>
  places.map(([at, height]) => ({ at, height }));

describe("settle", () => {
  it("puts a note level with its words", () => {
    expect(settle(notes([10, 20], [100, 20]), 4)).toEqual([10, 100]);
  });

  it("moves a note down when the one above needs the space", () => {
    expect(settle(notes([10, 20], [15, 20], [16, 20]), 4)).toEqual([10, 34, 58]);
  });

  it("keeps the selected note level, and the others make space", () => {
    expect(settle(notes([40, 20], [50, 20], [90, 60], [100, 20]), 4, 2)).toEqual([40, 64, 90, 154]);
    expect(settle(notes([40, 20], [50, 20], [100, 20]), 4, 1)).toEqual([26, 50, 100]);
  });

  it("never puts a note above the start", () => {
    expect(settle(notes([0, 20], [5, 20]), 4, 1)).toEqual([0, 24]);
  });

  it("never lets two notes touch, whichever is selected", () => {
    const many = Array.from({ length: 30 }, (_, index) => ({
      at: Math.floor(index / 4) * 25,
      height: 12 + ((index * 7) % 30),
    }));
    for (let level = -1; level < many.length; level += 1) {
      const tops = settle(many, 4, level < 0 ? undefined : level);
      for (const [index, { height }] of many.slice(0, -1).entries()) {
        expect((tops[index] ?? 0) + height + 4).toBeLessThanOrEqual(tops[index + 1] ?? 0);
      }
      expect(tops[0]).toBeGreaterThanOrEqual(0);
    }
  });
});
