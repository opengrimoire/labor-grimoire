import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { isOld, reach } from "./popup-line";

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

test("the popup says whether the app is there, and why not", async () => {
  const answers = [
    [
      { is: "done", value: { app: "0.1.0" } },
      { is: "open", app: "0.1.0" },
    ],
    [{ is: "waits" }, { is: "failed", why: "closed" }],
    [
      { is: "failed", why: "old_app" },
      { is: "failed", why: "old_app" },
    ],
    [undefined, { is: "failed", why: "unconnected" }],
    [
      { is: "done", value: "<b>app</b>" },
      { is: "failed", why: "unconnected" },
    ],
  ];
  for (const [answer, expected] of answers) {
    expect(await reach(() => Promise.resolve(answer))).toEqual(expected);
  }
  expect(await reach(() => Promise.reject(new Error("no worker")))).toEqual({
    is: "failed",
    why: "unconnected",
  });
});

test("only another version in the folder is a new one", async () => {
  const running = { version: "0.1.0", version_name: "0.1.0 (abc)" };
  const written = (manifest: unknown) => (): Promise<unknown> => Promise.resolve(manifest);
  expect(await isOld(running, written(running))).toBe(false);
  expect(await isOld(running, written({ version_name: "0.1.0 (def)" }))).toBe(true);
  expect(await isOld(running, written({}))).toBe(false);
  expect(await isOld(running, written(null))).toBe(false);
  expect(await isOld(running, () => Promise.reject(new Error("the folder is gone")))).toBe(false);
});
