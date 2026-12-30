import type { End } from "$lib/backend";

/** Years that the core accepts. They match `YEARS` in `crates/lg-core/src/date.rs`. */
const FIRST_YEAR = 1900;
const LAST_YEAR = 2100;

/** A date as the person writes it: a month of 1 to 12 or an empty text, and a year. */
export interface Parts {
  readonly month: string;
  readonly year: string;
}

/** Splits a date. The day stays out, because a CV does not have it. */
export function partsOf(date: string | null): Parts {
  const [year = "", month] = date?.split("-") ?? [];
  return { year, month: month === undefined ? "" : String(Number(month)) };
}

/**
 * Joins the parts to a date: `null` when both are empty, and `undefined` when they are not a date.
 *
 * @param before - The date that was there. It keeps its day when the month is the same.
 */
export function dateOf({ month, year }: Parts, before: string | null = null): string | null | undefined {
  const text = year.trim();
  if (text === "") return month === "" ? null : undefined;
  if (!/^\d{4}$/u.test(text) || Number(text) < FIRST_YEAR || Number(text) > LAST_YEAR) return undefined;
  const date = month === "" ? text : `${text}-${month.padStart(2, "0")}`;
  return date.length === 7 && before?.startsWith(date) === true ? before : date;
}

/** Writes a date with a short month, such as "Mar 2021". */
export function showDate(date: string, locale: string): string {
  const { month, year } = partsOf(date);
  if (month === "") return year;
  const day = new Date(Date.UTC(Number(year), Number(month) - 1));
  const name = new Intl.DateTimeFormat(locale, { month: "short", timeZone: "UTC" }).format(day);
  return `${name} ${year}`;
}

/** Names of the months. */
export function months(locale: string): string[] {
  const format = new Intl.DateTimeFormat(locale, { month: "long", timeZone: "UTC" });
  return Array.from({ length: 12 }, (_, month) => format.format(new Date(Date.UTC(2024, month))));
}

/**
 * Writes a period, or nothing when no date is known. A date that nobody knows is a question mark, so that it stays
 * visible.
 *
 * @param today - Word for something that has not ended.
 */
export function showPeriod(start: string | null, end: End, locale: string, today: string): string {
  if (start === null && end === null) return "";
  if (start !== null && start === end) return showDate(start, locale);
  const from = start === null ? "?" : showDate(start, locale);
  const to = end === null ? "?" : end === "current" ? today : showDate(end, locale);
  return `${from} – ${to}`;
}
