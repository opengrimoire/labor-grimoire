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
  const among = ["a", "b", "c"];
  expect(moved(view, "b", "up")).toEqual([{ change: "move", id: "b", by: "up", among }]);
  expect(moved(view, "b", "down")).toEqual([{ change: "move", id: "b", by: "down", among }]);
  expect([moved(view, "a", "up"), moved(view, "e", "down"), moved(view, "z", "down")]).toEqual([
    undefined,
    undefined,
    undefined,
  ]);
});
