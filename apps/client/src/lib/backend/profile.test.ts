import { expect, it } from "vitest";
import CHANGES from "../../../../../fixtures/boundary/changes.json";
import VIEW from "../../../../../fixtures/boundary/profile-view.json";
import { profileView, type Change } from "./profile";

it("the profile of the core has the shape that the interface reads", () => {
  expect(profileView(VIEW, "profile")).toEqual(VIEW);
});

it("a field that the interface does not know is an error, and it says which one", () => {
  const facts = [{ ...VIEW.dossier.profile.facts[0], mood: "good" }];
  const view = { ...VIEW, dossier: { ...VIEW.dossier, profile: { ...VIEW.dossier.profile, facts } } };
  expect(() => profileView(view, "profile")).toThrow("profile.dossier.profile.facts[0].mood");
});

/** The tests of the core read the same changes. */
const KNOWN: readonly Change[] = [
  { change: "write_detail", detail: "name", text: "Lucía Ferrer" },
  { change: "links", links: [{ label: "Portfolio", url: "https://example.com/lucia" }] },
  { change: "languages", languages: ["es", "en"] },
  { change: "add_introduction", id: "i1", direction: "front desk", language: "es", text: "Hola" },
  { change: "write_direction", id: "i1", direction: "sales" },
  { change: "add_entry", id: "e1", kind: "job", at: 0 },
  { change: "write_organization", id: "e1", text: "Hotel Mirador" },
  { change: "write_role", id: "e1", language: "es", text: "Recepcionista" },
  { change: "write_place", id: "e1", text: "Zapopan" },
  { change: "write_dates", id: "e1", start: "2021-03", end: "current" },
  { change: "entry_kind", id: "e1", kind: "volunteer" },
  {
    change: "add_fact",
    id: "f1",
    entry: "e1",
    fact: { kind: "statement" },
    language: "es",
    text: "Atendí",
    at: 0,
  },
  { change: "write_words", id: "f1", language: "en", text: "I served" },
  { change: "fact_kind", id: "f1", fact: { kind: "language", language: "en", level: "B2" } },
  { change: "join", id: "f1", other: "f2" },
  { change: "star", id: "f1", starred: true },
  { change: "move_fact", id: "f1", entry: null, at: 2 },
  { change: "move_entry", id: "e1", at: 1 },
  { change: "remove", ids: ["f1"] },
  { change: "confirm", ids: ["e1"] },
  { change: "swap_names", entries: ["e1"] },
  { change: "accept", review: "r1", matter: "m1" },
  {
    change: "place",
    review: "r1",
    matter: "m2",
    id: "f2",
    entry: "e1",
    fact: { kind: "certificate", organization: "Cruz Azul", date: "2024-05" },
  },
  { change: "dismiss", review: "r1", matters: ["m3"] },
  { change: "end_review", review: "r1" },
];

it("the interface asks for changes in the shape that the core reads", () => {
  expect(KNOWN).toEqual(CHANGES);
});
