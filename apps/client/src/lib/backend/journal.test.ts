import { expect, it } from "vitest";
import CHANGES from "../../../../../fixtures/boundary/journal-changes.json";
import JOURNAL from "../../../../../fixtures/boundary/journal-view.json";
import { journalView, type JournalChange } from "./journal";

const KNOWN: readonly JournalChange[] = [
  { change: "write_notes", text: "Preguntar por el turno.\nLlamar el lunes." },
  { change: "add_contact", id: "c1" },
  { change: "write_contact", id: "c1", field: "name", text: "Rosa Nieto" },
  { change: "write_contact", id: "c1", field: "role", text: "Recursos humanos" },
  { change: "write_contact", id: "c1", field: "email", text: "rosa@example.com" },
  { change: "write_contact", id: "c1", field: "phone", text: "222 555 0100" },
  { change: "remove_contact", id: "c1" },
];

it("the interface and the core agree on the shape of the notes and of their changes", () => {
  expect(journalView(JOURNAL, "journal")).toEqual(JOURNAL);
  expect(KNOWN).toEqual(CHANGES);
});
