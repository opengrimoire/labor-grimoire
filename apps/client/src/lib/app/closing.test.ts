import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Backend } from "$lib/backend";
import { Closing, PATIENCE } from "./closing.svelte";

const seen: string[] = [];
let ask: () => void = () => undefined;

const backend = {
  closing: () =>
    new Promise<void>((resolve) => {
      ask = resolve;
    }),
  stayOpen: () => {
    seen.push("answers");
    return Promise.resolve();
  },
  closeWindow: () => {
    seen.push("closed");
    return Promise.resolve();
  },
} as unknown as Backend;

/** The person closes the window, and everything that can happen at once happens. */
async function close(): Promise<void> {
  ask();
  await vi.advanceTimersByTimeAsync(0);
}

beforeEach(() => {
  vi.useFakeTimers();
  seen.length = 0;
});
afterEach(() => {
  vi.useRealTimers();
});

test("the window closes after the person leaves the field and everything is stored", async () => {
  const stored = Promise.withResolvers<boolean>();
  const field = document.body.appendChild(document.createElement("input"));
  field.addEventListener("blur", () => seen.push("left"));
  field.focus();
  const closing = new Closing();
  void closing.watch(backend, [
    { rest: () => Promise.resolve(true) },
    {
      rest: () => {
        seen.push("waits");
        return stored.promise;
      },
    },
  ]);
  expect(seen).toEqual([]);
  await close();
  expect(seen).toEqual(["answers", "left", "waits"]);
  stored.resolve(true);
  await vi.advanceTimersByTimeAsync(0);
  expect(seen).toEqual(["answers", "left", "waits", "closed"]);
  expect(closing.isAsked).toBe(false);
  field.remove();
});

test("the window stays open while something cannot be stored, until the person decides", async () => {
  let isStored = false;
  const closing = new Closing();
  void closing.watch(backend, [{ rest: () => Promise.resolve(isStored) }]);
  await close();
  expect(closing.isAsked).toBe(true);
  closing.stay();
  await vi.advanceTimersByTimeAsync(2 * PATIENCE);
  expect([closing.isAsked, seen]).toEqual([false, ["answers"]]);
  await close();
  expect(closing.isAsked).toBe(true);
  // The disk has space now, and the person closes the window again without an answer.
  isStored = true;
  await close();
  expect(seen).toEqual(["answers", "answers", "answers", "closed"]);
});

test("the person can close the window without what is not stored", async () => {
  const closing = new Closing();
  void closing.watch(backend, [{ rest: () => Promise.resolve(false) }]);
  await close();
  await closing.close();
  expect(seen).toEqual(["answers", "closed"]);
});

test("a slow disk brings the question, and the window closes when everything is stored", async () => {
  const stored = Promise.withResolvers<boolean>();
  const closing = new Closing();
  void closing.watch(backend, [{ rest: () => stored.promise }]);
  await close();
  await vi.advanceTimersByTimeAsync(PATIENCE - 1);
  expect(closing.isAsked).toBe(false);
  await vi.advanceTimersByTimeAsync(1);
  expect([closing.isAsked, seen]).toEqual([true, ["answers"]]);
  stored.resolve(true);
  await vi.advanceTimersByTimeAsync(0);
  expect(seen).toEqual(["answers", "closed"]);
});
