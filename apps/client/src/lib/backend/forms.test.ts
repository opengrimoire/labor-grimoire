import { expect, it } from "vitest";
import CHANGES from "../../../../../fixtures/boundary/library-changes.json";
import LIBRARY from "../../../../../fixtures/boundary/library-view.json";
import REPLIES from "../../../../../fixtures/boundary/replies.json";
import SHEET from "../../../../../fixtures/boundary/sheet-view.json";
import WAITING from "../../../../../fixtures/boundary/waiting-view.json";
import { libraryView, sheetView, waitingView, type LibraryChange, type Reply } from "./forms";

it("the questions and the saved answers of the core have the shape that the interface reads", () => {
  expect(sheetView(SHEET, "sheet")).toEqual(SHEET);
  expect(waitingView(WAITING, "waiting")).toEqual(WAITING);
  expect(libraryView(LIBRARY, "library")).toEqual(LIBRARY);
});

/** The tests of the core read the same replies and changes. */
const KNOWN_REPLIES: readonly Reply[] = [
  { reply: "write", value: { is: "text", text: "Sí, en Puebla" }, here: true },
  { reply: "write", value: { is: "options", options: ["Yes"] }, here: false },
  { reply: "write", value: { is: "checked", checked: true }, here: false },
  {
    reply: "write",
    value: { is: "salary", cents: 1_400_000, currency: "MXN", period: "month", basis: "net" },
    here: false,
  },
  { reply: "write", value: { is: "day", day: "2026-04-01" }, here: false },
  { reply: "write", value: { is: "notice", days: 14 }, here: false },
  { reply: "accept" },
  { reply: "clear" },
];
const KNOWN_CHANGES: readonly LibraryChange[] = [
  { change: "write", id: "a1", value: { is: "notice", days: 0 } },
  { change: "add", key: "k1", value: { is: "notice", days: 30 } },
  { change: "remove", id: "a1" },
  { change: "add_paragraph", place: "opening", language: "es", text: "Soy puntual." },
  { change: "write_paragraph", id: "p1", language: "en", text: "I am on time." },
];

it("the interface answers in the shape that the core reads", () => {
  expect(KNOWN_REPLIES).toEqual(REPLIES);
  expect(KNOWN_CHANGES).toEqual(CHANGES);
});
