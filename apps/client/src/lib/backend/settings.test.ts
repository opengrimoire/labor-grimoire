import { expect, it } from "vitest";
import SETTINGS from "../../../../../fixtures/boundary/settings.json";
import { CoreError, readError } from "./errors";
import { BACKUP_PROBLEMS, about, backupView, LEFT, lefts } from "./settings";
import { preferences, type Setting } from "./types";

/** The tests of the core store the same choices. */
const CHOICES: readonly Setting[] = [
  { name: "theme", value: "dark" },
  { name: "language", value: "es" },
  { name: "design", value: "serif" },
  { name: "paper", value: "a4" },
  { name: "paper", value: null },
  { name: "interval", value: 10 },
  { name: "help", value: true },
];

it("the interface and the core agree on the choices of the person", () => {
  expect(CHOICES).toEqual(SETTINGS.choices);
  expect(preferences(SETTINGS.preferences, "preferences")).toEqual(SETTINGS.preferences);
});

it("the interface and the core agree on what happens with all data", () => {
  expect(about(SETTINGS.about, "about")).toEqual(SETTINGS.about);
  expect(backupView(SETTINGS.backup, "backup")).toEqual(SETTINGS.backup);
  expect(lefts(SETTINGS.left, "left")).toEqual([...LEFT]);
  expect(SETTINGS.problems.map(({ detail }) => detail)).toEqual([...BACKUP_PROBLEMS]);
  for (const problem of SETTINGS.problems) {
    const error = readError(problem);
    expect(error).toBeInstanceOf(CoreError);
    expect(error).toMatchObject({ problem });
  }
});
