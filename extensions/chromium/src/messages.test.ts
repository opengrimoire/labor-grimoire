import { expect, test } from "vitest";
import shared from "../../../fixtures/boundary/extensions.json" with { type: "json" };
import { HOSTS } from "./app-line";
import {
  answer,
  BROWSERS,
  choices,
  FAILURES,
  filling,
  hello,
  lists,
  part,
  question,
  readRequest,
  saved,
  VERSION,
  type Ask,
} from "./messages";

const JOB = "018f3a1c-0000-7000-8000-000000000001";

test("the extension and the app know the same messages", () => {
  const [, , save, jobs, first, second, ...others] = shared.asks;
  expect([save, jobs].map((one) => readRequest(one, "request"))).toEqual([save, jobs]);
  const [country, resume] = [first, second].map((one) => question(one?.questions?.[0], "question"));
  if (!country || !resume) throw new Error("the file has no questions");
  const asks: readonly Ask[] = [
    { ask: "hello", browser: null },
    { ask: "hello", browser: "brave" },
    { ask: "lists", questions: [country] },
    { ask: "plan", job: JOB, page: "https://jobs.bakery.example/jobs/12/apply", questions: [resume] },
    { ask: "file", job: JOB, document: "cv", kind: "pdf", revision: null, part: 0 },
    { ask: "file", job: JOB, document: "letter", kind: "docx", revision: "abc", part: 1 },
    { ask: "accept", job: JOB, key: "k1", text: "Ana" },
    { ask: "forget", job: JOB, page: "https://jobs.bakery.example/jobs/12/apply", keys: ["k1", "k2"] },
    { ask: "keep", job: JOB, key: "k6", value: { is: "text", text: "Two days a month" } },
    { ask: "keep", job: JOB, key: "k6", value: { is: "options", options: ["Yes"] } },
    { ask: "keep", job: JOB, key: "k6", value: { is: "checked", checked: true } },
  ];
  expect([shared.asks[0], shared.asks[1], first, second, ...others]).toEqual(asks);
  expect(saved(shared.saved, "saved")).toEqual(shared.saved);
  expect(choices([shared.saved.job], "jobs")).toEqual([shared.saved.job]);
  expect(lists(shared.lists, "lists")).toEqual(shared.lists);
  expect(filling(shared.filling, "filling")).toEqual(shared.filling);
  expect(part(shared.part, "part")).toEqual(shared.part);
  expect(shared.version).toBe(VERSION);
  expect(shared.browsers).toEqual(BROWSERS);
  const answers = shared.answers.map((one) => answer(one, "answer").result);
  expect(answers.flatMap((one) => (one.is === "failed" ? [one.why] : []))).toEqual(FAILURES);
  expect(answers.flatMap((one) => (one.is === "done" ? [hello(one.value, "hello")] : []))).toEqual([
    { app: "0.1.0" },
  ]);
});

test("each extension starts the program of its own app", () => {
  expect(shared.hosts).toEqual(HOSTS);
});
