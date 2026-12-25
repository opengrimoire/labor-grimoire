import { expect, it } from "vitest";
import CV from "../../../../../fixtures/boundary/cv-view.json";
import ANSWERS from "../../../../../fixtures/boundary/new-answers.json";
import { cvView, type NewAnswer } from "./cv";

it("a CV of the core has the shape that the interface reads", () => {
  expect(cvView(CV, "cv")).toEqual(CV);
});

/** The tests of the core read the same answers. */
const KNOWN: readonly NewAnswer[] = [
  {
    requirement: "q1",
    id: "f9",
    entry: "e1",
    fact: { kind: "statement" },
    language: "es",
    text: "Preparé 80 platillos por turno",
  },
  {
    requirement: "q3",
    id: "f10",
    entry: null,
    fact: { kind: "language", language: "en", level: "A2" },
    language: "es",
    text: "Inglés",
  },
];

it("the interface writes the answer to a requirement in the shape that the core reads", () => {
  expect(KNOWN).toEqual(ANSWERS);
});
