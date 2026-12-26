import { expect, test } from "vitest";
import JOB from "../../../../../fixtures/boundary/job-view.json";
import type { JobRow } from "$lib/backend";
import { jobView } from "$lib/backend/job";
import { find, findable } from "./find";

const sample = jobView(JOB, "job");

function row(id: string, title: string, company: string, place = ""): JobRow {
  return { ...sample, id, opening: "The first words", about: { ...sample.about, title, company, place } };
}

const rows = findable(
  [
    row("j1", "Cajera", "Tienda Luna", "Mérida, Yucatán"),
    row("j2", "Baker", "Pan Nube", "Toluca"),
    row("j3", "", "Luna Azul"),
  ],
  ({ id }) => (id === "j2" ? "Ready" : "Saved"),
);
const found = (typed: string): string[] => find(rows, typed).map(({ id }) => id);

test("a job has every typed word, in any order and in any of its fields", () => {
  expect(found("luna")).toEqual(["j1", "j3"]);
  expect(found("luna cajera")).toEqual(["j1"]);
  expect(found("luna baker")).toEqual([]);
  expect(found("ready")).toEqual(["j2"]);
});

test("accents, capital letters and spaces make no difference", () => {
  expect(found("  MERIDA   yucatan ")).toEqual(["j1"]);
  expect(found("mérida")).toEqual(["j1"]);
  expect(found("   ")).toEqual(["j1", "j2", "j3"]);
});

test("a job without a title is found by the words that the list shows for it", () => {
  expect(found("first words")).toEqual(["j3"]);
});
