import { expect, it } from "vitest";
import FIND from "../../../../../fixtures/boundary/find-view.json";
import { companyOffers, findView, SITE_TROUBLES, type JobFilter } from "./find";

it("the interface reads the found jobs and the companies as the core writes them", () => {
  expect(findView(FIND.view, "view")).toEqual(FIND.view);
  expect(companyOffers([FIND.offer], "offers")).toEqual([FIND.offer]);
  expect(SITE_TROUBLES).toEqual(FIND.troubles);
});

it("the core reads a filter with these names", () => {
  const filter: JobFilter = {
    words: "ventas",
    country: "MX",
    with_unknown: true,
    is_remote: true,
    language: "es",
    board: "greenhouse/main/casanube",
    most: 100,
  };
  expect(filter).toEqual(FIND.filters[1]);
});
