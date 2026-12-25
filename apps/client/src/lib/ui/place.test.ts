import { expect, test } from "vitest";
import { placeBeside } from "./place";

const VIEW = { width: 800, height: 600 };

test("a surface goes below its anchor", () => {
  const place = placeBeside({ left: 100, top: 100, bottom: 132 }, { width: 200, height: 150 }, VIEW);
  expect(place).toEqual({ left: 100, top: 136, maxHeight: 456 });
});

test("a surface without space below goes above", () => {
  const place = placeBeside({ left: 100, top: 500, bottom: 532 }, { width: 200, height: 150 }, VIEW);
  expect(place).toEqual({ left: 100, top: 346, maxHeight: 488 });
});

test("a surface that fits nowhere takes the larger side and scrolls", () => {
  const place = placeBeside({ left: 100, top: 200, bottom: 232 }, { width: 200, height: 900 }, VIEW);
  expect(place).toEqual({ left: 100, top: 236, maxHeight: 356 });
});

test("a surface stays inside the window", () => {
  const right = placeBeside({ left: 700, top: 100, bottom: 132 }, { width: 200, height: 50 }, VIEW);
  expect(right.left).toBe(592);
  const wide = placeBeside({ left: 700, top: 100, bottom: 132 }, { width: 900, height: 50 }, VIEW);
  expect(wide.left).toBe(8);
});
