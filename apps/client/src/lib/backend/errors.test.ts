import { expect, it } from "vitest";
import { CoreError, readError } from "./errors";

it("an error of the core keeps its kind, and anything else stays as it is", () => {
  const error = readError({ kind: "not_kept", detail: "full" });
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ problem: { kind: "not_kept", detail: "full" } });
  expect(readError({ kind: "too_long" })).toMatchObject({ problem: { kind: "too_long" } });
  for (const other of [{ kind: "new_kind", detail: "" }, { kind: "not_kept" }, "text", null])
    expect(readError(other)).toBe(other);
});
