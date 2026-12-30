import { expect, test } from "vitest";
import { groupsOf, isGone } from "./groups";
import type { FilledField, FilledForm } from "./messages";

type Shape = Pick<FilledField, "is" | "state"> & Partial<FilledField>;

function formOf(...fields: readonly Shape[]): FilledForm {
  return {
    is: "filled",
    form: 1,
    page: "https://jobs.bakery.example/apply",
    job: { id: "1", title: "Head baker", company: "" },
    docx: [],
    fields: fields.map((field, position) => ({
      key: String(position),
      label: `Question ${String(position)}`,
      group: "",
      written: null,
      text: "",
      reuse: "no",
      ...field,
    })),
  };
}

test("each field is in one group, with the reason why it needs the person", () => {
  const cases: readonly (readonly [FilledField["is"], FilledField["state"], string, string | undefined])[] = [
    ["ready", "filled", "filled", undefined],
    ["look", "filled", "filled", undefined],
    ["look", "empty", "confirm", undefined],
    ["ready", "empty", "confirm", undefined],
    ["ready", "has_value", "confirm", "has_value"],
    ["look", "has_value", "confirm", "has_value"],
    ["ready", "not_kept", "open", "not_kept"],
    ["look", "by_hand", "open", "by_hand"],
    ["ready", "no_file", "open", "no_file"],
    ["ready", "gone", "open", "gone"],
    ["open", "empty", "open", undefined],
    ["open", "has_value", "open", "answered"],
    ["open", "gone", "open", "gone"],
    ["unknown", null, "open", "unknown"],
    ["yours", null, "yours", undefined],
  ];
  for (const [is, state, group, reason] of cases) {
    const groups = Object.entries(groupsOf(formOf({ is, state }))).filter(([, rows]) => rows.length > 0);
    expect(groups, `${is} ${String(state)}`).toEqual([[group, [expect.objectContaining({ reason })]]]);
  }
});

test("a form is gone only when the page has none of its fields", () => {
  const gone = { is: "ready", state: "gone" } as const;
  const yours = { is: "yours", state: null } as const;
  expect(isGone(formOf(gone, yours, { is: "ready", state: "no_file" }))).toBe(true);
  expect(isGone(formOf(gone, { is: "open", state: "empty" }))).toBe(false);
  expect(isGone(formOf(yours))).toBe(false);
});

test("only an answer that other forms can use is offered for them", () => {
  const reasonOf = (state: FilledField["state"], reuse: FilledField["reuse"]): string | undefined =>
    groupsOf(formOf({ is: "open", state, reuse })).open[0]?.reason;
  expect(reasonOf("empty", "possible")).toBeUndefined();
  expect(reasonOf("has_value", "possible")).toBe("reusable");
  expect(reasonOf("has_value", "no")).toBe("answered");
  expect(reasonOf("has_value", "kept")).toBe("kept");
  expect(reasonOf("gone", "possible")).toBe("gone");
});
