import { expect, it } from "vitest";
import FIND from "../../../../../fixtures/boundary/find-view.json";
import REMOTE from "../../../../../fixtures/boundary/remote-view.json";
import {
  companyOffers,
  findView,
  localCompanies,
  remoteView,
  SITE_TROUBLES,
  type JobFilter,
  type RemoteSearch,
} from "./find";

it("the interface reads the found jobs and the companies as the core writes them", () => {
  expect(findView(FIND.view, "view")).toEqual(FIND.view);
  expect(companyOffers([FIND.offer], "offers")).toEqual([FIND.offer]);
  expect(localCompanies(FIND.local, "local")).toEqual(FIND.local);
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

it("the interface reads the remote jobs as the core writes them", () => {
  const search: RemoteSearch = { words: "soporte", country: "MX", page: 1 };
  expect(search).toEqual(REMOTE.search);
  expect(remoteView(REMOTE.view, "view")).toEqual(REMOTE.view);
});
