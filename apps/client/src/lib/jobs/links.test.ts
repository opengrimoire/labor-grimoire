import { describe, expect, it } from "vitest";
import type { CvView } from "$lib/backend";
import { Links } from "./links.svelte";

const line = (id: string, ...requirements: string[]): CvView["lines"][number] => ({
  id,
  kind: "fact",
  text: id,
  entry: null,
  reasons: requirements.map((requirement) => ({ reason: "answers", requirement })),
});

const VIEW: CvView = {
  revision: "r1",
  pages: [],
  lines: [line("f1", "q1", "q2"), line("f2", "q1"), line("f3")],
  others: [{ id: "f4", kind: "fact", text: "f4", entry: null, is_left_out: true }],
  groups: [],
  coverage: [
    { requirement: "q1", answer: "shown", facts: ["f1", "f4"], close: ["f2"], is_own: false },
    { requirement: "q2", answer: "unclear", facts: [], close: ["f1"], is_own: false },
    { requirement: "q3", answer: "shown", facts: ["f4"], close: [], is_own: false },
    { requirement: "q4", answer: "missing", facts: [], close: [], is_own: true },
  ],
  missing_signs: [],
  is_longer: false,
  language: "es",
  is_language_chosen: false,
  length: "one",
  design: "sans",
};

describe("Links", () => {
  it("says what the profile has about each requirement", () => {
    const links = new Links(() => VIEW);
    const standing = (id: string): unknown => links.answersOf(id)?.standing;
    expect(["q1", "q2", "q3", "q4", "q5"].map(standing)).toEqual([
      "shown",
      "unclear",
      "aside",
      "missing",
      undefined,
    ]);
    expect(links.answersOf("q1")?.shown).toBe(1);
  });

  it("marks the same pairs from both sides", () => {
    const links = new Links(() => VIEW);
    for (const { requirement } of VIEW.coverage) {
      links.pick("requirement", requirement);
      expect([...links.requirements]).toEqual([requirement]);
      const marked = [...links.lines];
      for (const { id } of VIEW.lines) {
        links.pick("line", id);
        expect(links.requirements.has(requirement), `${requirement} and ${id}`).toBe(marked.includes(id));
      }
    }
  });

  it("marks what is only close when nothing answers the requirement", () => {
    const links = new Links(() => VIEW);
    links.pick("requirement", "q1");
    expect([...links.lines]).toEqual(["f1"]);
    links.pick("requirement", "q2");
    expect([...links.lines]).toEqual(["f1"]);
  });

  it("selects nothing when the selected thing is pressed again", () => {
    const links = new Links(() => VIEW);
    links.toggle("line", "f1");
    links.toggle("line", "f1");
    expect([links.lines.size, links.requirements.size]).toEqual([0, 0]);
  });
});
