import { expect, test } from "vitest";
import { dateOf, partsOf, showPeriod } from "./dates";

test("a date keeps its day until the person changes the month", () => {
  const before = "2021-03-15";
  expect(partsOf(before)).toEqual({ month: "3", year: "2021" });
  expect(dateOf(partsOf(before), before)).toBe(before);
  expect(dateOf({ month: "4", year: "2021" }, before)).toBe("2021-04");
  expect(dateOf({ month: "", year: "2021" }, before)).toBe("2021");
  expect(dateOf({ month: "12", year: " 2021 " })).toBe("2021-12");
});

test("what is not a date is not sent", () => {
  expect(dateOf({ month: "", year: "" })).toBeNull();
  for (const [month, year] of [
    ["3", ""],
    ["", "20"],
    ["", "1899"],
    ["", "2101"],
    ["", "abcd"],
  ] as const) {
    expect(dateOf({ month, year })).toBeUndefined();
  }
});

test("a period shows what is not known", () => {
  const show = (start: string | null, end: string | null): string =>
    showPeriod(start, end, "en-US", "present");
  expect(show("2021-03-15", "current")).toBe("Mar 2021 – present");
  expect(show("2019", null)).toBe("2019 – ?");
  expect(show(null, "2018-06")).toBe("? – Jun 2018");
  expect(show("2020-02", "2020-02")).toBe("Feb 2020");
  expect(show(null, null)).toBe("");
  expect(showPeriod("2021-03", "2021-04", "es-MX", "actualidad")).toBe("mar 2021 – abr 2021");
});
