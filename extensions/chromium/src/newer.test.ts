import { expect, test, vi } from "vitest";
import { isOld } from "./newer";

test("only another version in the folder is a new one", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const running = { version: "0.1.0", version_name: "0.1.0 (abc)" };
  const written = (manifest: unknown) => (): Promise<unknown> => Promise.resolve(manifest);
  expect(await isOld(running, written(running))).toBe(false);
  expect(await isOld(running, written({ version_name: "0.1.0 (def)" }))).toBe(true);
  expect(await isOld(running, written({}))).toBe(false);
  expect(await isOld(running, written(null))).toBe(false);
  expect(await isOld(running, () => Promise.reject(new Error("the folder is gone")))).toBe(false);
  vi.restoreAllMocks();
});
