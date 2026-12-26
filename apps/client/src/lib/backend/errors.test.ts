import { expect, it } from "vitest";
import LINKED from "../../../../../fixtures/boundary/linked-jobs.json";
import { CoreError, readError } from "./errors";

it("an error of the core keeps its kind, and anything else stays as it is", () => {
  const error = readError({ kind: "not_kept", detail: "full" });
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ problem: { kind: "not_kept", detail: "full" } });
  expect(readError({ kind: "too_long" })).toMatchObject({ problem: { kind: "too_long" } });
  for (const other of [{ kind: "new_kind", detail: "" }, { kind: "not_kept" }, "text", null])
    expect(readError(other)).toBe(other);
});

it("every reason of the core for a link without a job is known", () => {
  for (const problem of LINKED.problems) expect(readError(problem)).toMatchObject({ problem });
  expect(String(readError(LINKED.problems[1]))).toContain("link: forbidden, LinkedIn");
  expect(readError({ kind: "link", detail: { why: "new_reason" } })).not.toBeInstanceOf(CoreError);
});
