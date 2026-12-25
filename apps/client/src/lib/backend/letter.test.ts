import { expect, it } from "vitest";
import CHANGES from "../../../../../fixtures/boundary/letter-changes.json";
import LETTER from "../../../../../fixtures/boundary/letter-view.json";
import { letterView, type LetterChange } from "./letter";

/** The tests of the core read the same changes. */
const KNOWN: readonly LetterChange[] = [
  { change: "write", place: "why", text: "Vivo cerca." },
  { change: "reset", place: "greeting" },
  { change: "take", id: "p1" },
  { change: "keep", place: "opening" },
  { change: "add_fact", id: "f1" },
  { change: "drop_fact", id: "f1" },
  { change: "discard" },
];

it("the interface and the core agree on the shape of a letter and of its changes", () => {
  expect(letterView(LETTER, "letter")).toEqual(LETTER);
  expect(KNOWN).toEqual(CHANGES);
});
