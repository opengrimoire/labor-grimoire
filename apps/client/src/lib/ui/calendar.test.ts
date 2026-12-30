import { describe, expect, it } from "vitest";
import { addDays, addMonths, isSameMonth, moveDay, today, weeksOf } from "./calendar";

const SUNDAY = 7;
const key = (name: string, shiftKey = false): KeyboardEvent => ({ key: name, shiftKey }) as KeyboardEvent;

describe("days", () => {
  it("move over the end of a month and of a year", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2028-03-01", -1)).toBe("2028-02-29");
  });

  it("stay in the month when it is shorter", () => {
    expect(addMonths("2027-01-31", 1)).toBe("2027-02-28");
    expect(addMonths("2027-03-31", -1)).toBe("2027-02-28");
    expect(addMonths("2026-12-15", 1)).toBe("2027-01-15");
  });

  it("come from the clock of the person, also late in the evening", () => {
    expect(today(new Date(2027, 0, 15, 23, 59))).toBe("2027-01-15");
    expect(today(new Date(2027, 0, 15, 0, 1))).toBe("2027-01-15");
  });
});

describe("the weeks of a month", () => {
  it("begin with the first day of the week", () => {
    // January 1, 2027 is a Friday.
    expect(weeksOf("2027-01-15", 1)[0]?.[0]).toBe("2026-12-28");
    expect(weeksOf("2027-01-15", SUNDAY)[0]?.[0]).toBe("2026-12-27");
  });

  it("have every day of the month once", () => {
    for (const month of ["2027-01-01", "2027-02-01", "2027-05-01", "2028-02-01"]) {
      const days = weeksOf(month, SUNDAY)
        .flat()
        .filter((day) => isSameMonth(day, month));
      expect(new Set(days).size).toBe(days.length);
      expect(days[0]).toBe(month);
      expect(days.at(-1)).toBe(addDays(addMonths(month, 1), -1));
    }
  });
});

describe("the keys of a calendar", () => {
  it("move by a day, a week, a month and a year", () => {
    expect(moveDay(key("ArrowRight"), "2027-01-31", 1)).toBe("2027-02-01");
    expect(moveDay(key("ArrowUp"), "2027-01-15", 1)).toBe("2027-01-08");
    expect(moveDay(key("PageDown"), "2027-01-31", 1)).toBe("2027-02-28");
    expect(moveDay(key("PageUp", true), "2027-01-15", 1)).toBe("2026-01-15");
    expect(moveDay(key("a"), "2027-01-15", 1)).toBeUndefined();
  });

  it("go to the ends of the week of the locale", () => {
    // January 15, 2027 is a Friday.
    expect(moveDay(key("Home"), "2027-01-15", 1)).toBe("2027-01-11");
    expect(moveDay(key("End"), "2027-01-15", 1)).toBe("2027-01-17");
    expect(moveDay(key("Home"), "2027-01-15", SUNDAY)).toBe("2027-01-10");
  });
});
