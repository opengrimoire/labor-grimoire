import { expect, it } from "vitest";
import { CoreError, readError } from "./errors";

it("an error of the core keeps its kind, and anything else stays as it is", () => {
  const error = readError({ kind: "data", detail: "full disk" });
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ kind: "data", detail: "full disk" });
  for (const other of [{ kind: "new_kind", detail: "" }, { kind: "data" }, "text", null])
    expect(readError(other)).toBe(other);
});
