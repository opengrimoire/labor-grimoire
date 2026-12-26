import { expect, it } from "vitest";
import HELP from "../../../../../fixtures/boundary/help.json";
import { CoreError, readError } from "./errors";
import { help, helpStep, proposals, type HelpAsk, type NewTruth } from "./help";

/** The tests of the core read the same questions. */
const ASKS: readonly HelpAsk[] = [
  { task: "cv", review: "r1" },
  { task: "requirements", job: "j1" },
  { task: "reword", job: "j1", facts: ["f1"] },
  { task: "translate", language: "en", facts: ["f1", "s1"] },
  { task: "letter", job: "j1" },
  { task: "answer", job: "j1", key: "q1" },
];
const TRUTHS: readonly NewTruth[] = [
  { entry: "e1", fact: { kind: "statement" }, text: "Coordiné a 4 personas." },
  { entry: null, fact: { kind: "skill" }, text: "Excel" },
];

it("the interface and the core agree on the shape of the help", () => {
  expect(ASKS).toEqual(HELP.asks);
  expect(TRUTHS).toEqual(HELP.truths);
  expect(help(HELP.help, "help")).toEqual(HELP.help);
  expect(proposals(HELP.proposals, "proposals")).toEqual(HELP.proposals);
  expect(helpStep(HELP.step, "step")).toEqual(HELP.step);
});

it("the interface knows every reason why help is not possible", () => {
  for (const problem of HELP.problems) {
    const error = readError(problem);
    expect(error).toBeInstanceOf(CoreError);
    expect(error).toMatchObject({ problem });
  }
});
