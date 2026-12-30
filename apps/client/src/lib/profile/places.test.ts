import { expect, test } from "vitest";
import { nearest, placeAt, placeInAll, step, type Box, type Group } from "./places";

/** What the core does with a position. */
function moved(all: readonly string[], id: string, at: number): string {
  const others = all.filter((other) => other !== id);
  return others.toSpliced(at, 0, id).join("");
}

test("a skill moves among the skills, and the languages between them stay where they are", () => {
  const all = ["a", "X", "b", "Y", "c"];
  const skills = ["a", "b", "c"];
  const to = (id: string, place: number): string => moved(all, id, placeInAll(all, skills, place, id));
  expect([to("a", 1), to("a", 2), to("c", 0), to("b", 1)]).toEqual(["XbYac", "XbYca", "caXbY", "aXYbc"]);
  expect(placeInAll(all, skills, 3)).toBe(5);
  expect(placeInAll(["X", "Y"], [], 0)).toBe(2);
});

test("a step at the end of a job goes to the next job", () => {
  const groups: Group[] = [
    { entry: "e1", ids: ["a", "b"] },
    { entry: "e2", ids: [] },
    { entry: "e3", ids: ["c", "d"] },
  ];
  expect(step(groups, "a", 1)).toEqual({ entry: "e1", to: 1 });
  expect(step(groups, "b", 1)).toEqual({ entry: "e2", to: 0 });
  expect(step(groups, "c", -1)).toEqual({ entry: "e2", to: 0 });
  expect(step(groups, "a", -1)).toBeUndefined();
  expect(step(groups, "d", 1)).toBeUndefined();
  expect(step(groups.toSpliced(1, 1), "c", -1)).toEqual({ entry: "e1", to: 2 });
});

const box = (left: number, top: number): Box => ({ left, top, right: left + 100, bottom: top + 20 });

test("the place under the pointer counts lines in a column and in rows", () => {
  const column = [box(0, 0), box(0, 20), box(0, 40)];
  expect([5, 15, 35, 90].map((y) => placeAt({ x: 90, y }, column))).toEqual([0, 1, 2, 3]);
  const rows = [box(0, 0), box(100, 0), box(200, 0), box(0, 20), box(100, 20)];
  expect(placeAt({ x: 120, y: 10 }, rows)).toBe(1);
  expect(placeAt({ x: 180, y: 10 }, rows)).toBe(2);
  expect(placeAt({ x: 10, y: 30 }, rows)).toBe(3);
  expect(placeAt({ x: 290, y: 30 }, rows)).toBe(5);
});

test("a point outside belongs to the nearest list", () => {
  const lists = [
    { name: "first", box: box(0, 0) },
    { name: "second", box: box(0, 100) },
  ];
  expect(nearest({ x: 300, y: 45 }, lists)?.name).toBe("first");
  expect(nearest({ x: 50, y: 90 }, lists)?.name).toBe("second");
  expect(nearest({ x: 0, y: 0 }, lists.slice(2))).toBeUndefined();
});
