import { expect, it } from "vitest";
import CHANGES from "../../../../../fixtures/boundary/job-changes.json";
import FILES from "../../../../../fixtures/boundary/files-view.json";
import HAPPENED from "../../../../../fixtures/boundary/happened.json";
import JOB from "../../../../../fixtures/boundary/job-view.json";
import JOBS from "../../../../../fixtures/boundary/jobs-view.json";
import LIFE from "../../../../../fixtures/boundary/life.json";
import LINKED from "../../../../../fixtures/boundary/linked-jobs.json";
import REMINDS from "../../../../../fixtures/boundary/reminds.json";
import SIGNS from "../../../../../fixtures/boundary/signs.json";
import {
  ACTIONS,
  FAILURES,
  jobsView,
  jobView,
  LIMIT_SIGNS,
  linkedJob,
  OUTCOMES,
  REGIONS,
  SCAM_SIGNS,
  STATES,
  type Happened,
  type Remind,
  type JobChange,
} from "./job";
import { filesView } from "./files";

it("a job of the core has the shape that the interface reads", () => {
  expect(jobView(JOB, "job")).toEqual(JOB);
  expect(jobsView(JOBS, "jobs")).toEqual(JOBS);
  expect(filesView(FILES, "files")).toEqual(FILES);
});

it("the interface knows every sign and region of the core", () => {
  expect({ scams: SCAM_SIGNS, limits: LIMIT_SIGNS, regions: REGIONS }).toEqual(SIGNS);
});

it("the interface knows every state, failure and end of an application", () => {
  expect({ states: STATES, actions: ACTIONS, failures: FAILURES, outcomes: OUTCOMES }).toEqual(LIFE);
});

/** The tests of the core read the same events. */
const EVENTS: readonly Happened[] = [
  { event: "prepare" },
  { event: "send", on: null },
  { event: "send", on: "2026-03-09" },
  { event: "correct", on: "2026-03-08" },
  { event: "talk" },
  { event: "close", outcome: "no_answer", on: null },
  { event: "close", outcome: "offer_accepted", on: "2026-03-10" },
  { event: "back" },
];

it("the interface tells what happened in the shape that the core reads", () => {
  expect(EVENTS).toEqual(HAPPENED);
});

/** The tests of the core read the same changes. */
const KNOWN: readonly JobChange[] = [
  { change: "write", field: "title", text: "Cocinera de línea" },
  { change: "write", field: "company", text: "Casa Nube" },
  { change: "write", field: "place", text: "Puebla" },
  { change: "write", field: "salary", text: "$12,000 al mes" },
  { change: "write", field: "contract", text: "" },
  { change: "write_address", text: "casanube.example.mx/empleos" },
  { change: "write_address", text: "" },
  { change: "write_posted", date: "2026-03-02" },
  { change: "write_posted", date: null },
  { change: "choose_language", language: "en" },
  { change: "add_requirement", id: "s1", start: 12, end: 40 },
  { change: "weigh", id: "q1", weight: "wanted" },
  { change: "count", id: "q1", relevant: false },
  { change: "answer", id: "q1", answers: ["f1", "f2"] },
  { change: "answer", id: "q1", answers: [] },
  { change: "answer", id: "q1", answers: null },
  { change: "add_answer", id: "q1", answer: "f1" },
  { change: "drop_answer", id: "q1", answer: "f1" },
  { change: "decide", id: "f1", decision: "keep" },
  { change: "decide", id: "f1", decision: "leave_out" },
  { change: "decide", id: "f1", decision: "automatic" },
  { change: "move", id: "f1", by: "down", among: ["f1", "f2"] },
  { change: "move", id: "f1", by: "up", among: ["f2", "f1"] },
  { change: "choose_cv_language", language: "en" },
  { change: "choose_cv_language", language: null },
  { change: "choose_length", length: "two" },
];

it("the interface asks for changes of a job in the shape that the core reads", () => {
  expect(KNOWN).toEqual(CHANGES);
});

it("the interface makes the reminders that the core reads", () => {
  const reminds: readonly Remind[] = [
    { remind: "later" },
    { remind: "on", day: "2026-03-20" },
    { remind: "never" },
  ];
  expect(reminds).toEqual(REMINDS);
});

it("the interface reads what a link gives", () => {
  expect(LINKED.links.map((link) => linkedJob(link, "link"))).toEqual(LINKED.links);
});
