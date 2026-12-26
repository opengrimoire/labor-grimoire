import { expect, test } from "vitest";
import shared from "../../../fixtures/boundary/extensions.json" with { type: "json" };
import { HOSTS } from "./app-line";
import { answer, BROWSERS, FAILURES, hello, readRequest, saved, VERSION, type Ask } from "./messages";

test("the extension and the app know the same messages", () => {
  const [first, second, ...requests] = shared.asks;
  const hellos: readonly Ask[] = [
    { ask: "hello", browser: null },
    { ask: "hello", browser: "brave" },
  ];
  expect([first, second]).toEqual(hellos);
  expect(requests.map((one) => readRequest(one, "request"))).toEqual(requests);
  expect(requests.map(({ ask }) => ask)).toEqual(["save_job"]);
  expect(saved(shared.saved, "saved")).toEqual(shared.saved);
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
