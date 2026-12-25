import { expect, it } from "vitest";
import type { CvLine, CvView } from "$lib/backend";
import { en } from "$lib/texts/en";
import { isKept, moved, reasonText } from "./reasons";

const line = (...reasons: CvLine["reasons"]): CvLine => ({
  id: "f1",
  kind: "fact",
  text: "Python",
  entry: null,
  reasons,
});

it("says each reason except the requirements", () => {
  const { sheet } = en.jobs;
  const text = reasonText(sheet, line({ reason: "answers", requirement: "q1" }, { reason: "starred" }));
  expect(text).toBe(sheet.reasons.starred);
  expect(reasonText(sheet, line({ reason: "answers", requirement: "q1" }))).toBe("");
});

it("knows what the person keeps", () => {
  expect([isKept(line({ reason: "kept" })), isKept(line({ reason: "space" }))]).toEqual([true, false]);
});

it("moves a line only inside its job or section", () => {
  const view = {
    groups: [
      ["a", "b", "c"],
      ["d", "e"],
    ],
  } as unknown as CvView;
  expect(moved(view, "b", -1)).toEqual(["b", "a", "c"]);
  expect(moved(view, "b", 1)).toEqual(["a", "c", "b"]);
  expect([moved(view, "a", -1), moved(view, "e", 1), moved(view, "z", 1)]).toEqual([
    undefined,
    undefined,
    undefined,
  ]);
});
