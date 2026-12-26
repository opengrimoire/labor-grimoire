import { expect, test } from "vitest";
import JOBS from "../../../../../fixtures/boundary/jobs-view.json";
import type { JobRow } from "$lib/backend";
import { jobsView } from "$lib/backend/job";
import { en } from "$lib/texts/en";
import { stateText, stepsOf } from "./life";

const t = en.jobs.life;

function row(changes: Partial<JobRow>): JobRow {
  const [first] = jobsView(JOBS, "jobs").jobs;
  if (!first) throw new Error("the example has no job");
  return { ...first, sent: null, closed: null, ...changes };
}

const labels = (one: JobRow): string[] => stepsOf(t, one).map(({ label }) => label);

test("an application that was not sent can only end because the person leaves it", () => {
  const saved = row({ state: "saved", can: ["prepare", "send", "close"] });
  expect(labels(saved)).toEqual([t.prepare, t.send, t.close.withdrawn]);
});

test("one that was sent can end in each way, and one step back is last", () => {
  const sent = row({ state: "sent", sent: "2026-03-02", can: ["talk", "close", "back"] });
  expect(labels(sent)).toEqual([t.talk, ...Object.values(t.close), t.back]);
});

test("one that ended says how", () => {
  const closed = row({ state: "closed", closed: { outcome: "rejected", on: "2026-03-09" }, can: ["back"] });
  expect(stateText(t, closed)).toBe(t.ends.rejected);
  expect(stateText(t, row({ state: "ready" }))).toBe(t.states.ready);
});
