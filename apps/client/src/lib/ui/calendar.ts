/** Days are texts such as "2027-01-15". They have no hour, so no time zone can move them. */

const DAYS_OF_WEEK = 7;
/** Rows of a month that begins late in the week. All months have them, so the calendar does not change its height. */
const WEEKS = 6;
const MONTHS_OF_YEAR = 12;
/** First day of the week when the browser engine does not know it: Monday, as in ISO 8601. */
const MONDAY = 1;

function read(day: string): Date {
  return new Date(`${day}T00:00:00Z`);
}

function write(date: Date): string {
  return date.toISOString().slice(0, "2027-01-15".length);
}

/** The day of the clock of the person. */
export function today(now = new Date()): string {
  return write(new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())));
}

/** A day that is some days later, or earlier with a negative number. */
export function addDays(day: string, days: number): string {
  const date = read(day);
  date.setUTCDate(date.getUTCDate() + days);
  return write(date);
}

/** The same day some months later, or the last day of that month when it is shorter. */
export function addMonths(day: string, months: number): string {
  const date = read(day);
  const chosen = date.getUTCDate();
  date.setUTCDate(1);
  date.setUTCMonth(date.getUTCMonth() + months);
  const last = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 0)).getUTCDate();
  date.setUTCDate(Math.min(chosen, last));
  return write(date);
}

/** Whether both days are in one month. */
export function isSameMonth(one: string, other: string): boolean {
  return one.slice(0, "2027-01".length) === other.slice(0, "2027-01".length);
}

/** How a locale says its first day of the week. Older engines have a value and newer ones a method. */
interface WithWeek {
  readonly weekInfo?: { readonly firstDay: number };
  readonly getWeekInfo?: () => { readonly firstDay: number };
}

/** First day of the week of a locale, from 1 for Monday to 7 for Sunday. */
export function firstDayOf(locale: string): number {
  const known: WithWeek = new Intl.Locale(locale);
  return (known.getWeekInfo?.() ?? known.weekInfo)?.firstDay ?? MONDAY;
}

/** The weeks that show the month of a day, with the days of the months beside it. */
export function weeksOf(day: string, firstDay: number): string[][] {
  const first = `${day.slice(0, "2027-01".length)}-01`;
  const before = (read(first).getUTCDay() - firstDay + DAYS_OF_WEEK) % DAYS_OF_WEEK;
  return Array.from({ length: WEEKS }, (_, week) =>
    Array.from({ length: DAYS_OF_WEEK }, (_, at) => addDays(first, week * DAYS_OF_WEEK + at - before)),
  );
}

/**
 * The day that a key goes to in a calendar, or none if the key does not move.
 *
 * @param firstDay - First day of the week, as {@link firstDayOf} gives it.
 */
export function moveDay({ key, shiftKey }: KeyboardEvent, day: string, firstDay: number): string | undefined {
  const place = (read(day).getUTCDay() - firstDay + DAYS_OF_WEEK) % DAYS_OF_WEEK;
  switch (key) {
    case "ArrowLeft":
      return addDays(day, -1);
    case "ArrowRight":
      return addDays(day, 1);
    case "ArrowUp":
      return addDays(day, -DAYS_OF_WEEK);
    case "ArrowDown":
      return addDays(day, DAYS_OF_WEEK);
    case "Home":
      return addDays(day, -place);
    case "End":
      return addDays(day, DAYS_OF_WEEK - 1 - place);
    case "PageUp":
      return addMonths(day, shiftKey ? -MONTHS_OF_YEAR : -1);
    case "PageDown":
      return addMonths(day, shiftKey ? MONTHS_OF_YEAR : 1);
    default:
      return undefined;
  }
}

/** Writes a day in a language. */
export function dayText(day: string, locale: string, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat(locale, { ...options, timeZone: "UTC" }).format(read(day));
}
