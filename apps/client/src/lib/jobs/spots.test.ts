import { expect, it } from "vitest";
import type { CvPage } from "$lib/backend";
import { spotsOn } from "./spots";

const page = (...places: CvPage["places"]): CvPage => ({ width: 600, height: 800, svg: "", places });
const area = { x: 61.5, y: 81.5, width: 297, height: 13 };

it("places a line in parts of its page, with a little room", () => {
  const [[spot] = []] = spotsOn([page({ source: "f1", areas: [area] })]);
  expect(spot?.boxes).toEqual([{ left: "10%", top: "10%", width: "50%", height: "2%" }]);
});

it("knows on which page a text starts", () => {
  const found = spotsOn([
    page({ source: "f1", areas: [area] }, { source: "f2", areas: [area] }),
    page({ source: "f2", areas: [area] }, { source: "f3", areas: [area] }),
  ]);
  expect(found.map((spots) => spots.map(({ isStart }) => isStart))).toEqual([
    [true, true],
    [false, true],
  ]);
});
