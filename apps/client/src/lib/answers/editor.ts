import type { Answer, Basis, FormQuestion, Period } from "$lib/backend";

/** How the person writes the answer of a question. */
export type Editor = "options" | "several" | "check" | "salary" | "start" | "day" | "long" | "line";

/** Kinds of `Kind` in `crates/lg-forms/src/kind.rs` whose answer is an amount. */
const SALARIES: readonly string[] = ["expected_salary", "current_salary"];
/** The kind that asks when the person can start. */
const START = "start_date";

/**
 * Chooses the editor of a question, or none when the answer is a file.
 *
 * @param kind - What the app thinks that the question asks, or an empty text.
 */
export function editorOf({ input, options }: FormQuestion, kind: string): Editor | undefined {
  if (input === "file") return undefined;
  if (input === "choices") return "several";
  if (input === "choice" || options.length > 0) return "options";
  if (input === "checkbox") return "check";
  if (input === "date") return "day";
  if (SALARIES.includes(kind)) return "salary";
  if (kind === START) return "start";
  return input === "long_text" ? "long" : "line";
}

/** Times until a new work that a person usually says, in days. */
export const NOTICES = [0, 7, 14, 30] as const;

/** The most units of a currency that the core accepts. It matches `MOST_MONEY` in `crates/lg-forms/src/answer.rs`. */
const MOST_MONEY = 1_000_000_000;
const CENTS = 100;

/** Cents of an amount that the person wrote, or nothing when it is not one: "14,000", "17.50" or "$14 000". */
export function centsOf(text: string): number | undefined {
  const clean = text.replaceAll(/[\s$]/gu, "");
  // A comma has to divide thousands, because "17,50" could also be cents.
  const isAmount = /^(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d{1,2})?$/u.test(clean);
  if (!isAmount) return undefined;
  const [units = "", cents = ""] = clean.replaceAll(",", "").split(".");
  const all = Number(units) * CENTS + Number(cents.padEnd(2, "0"));
  return all > 0 && all <= MOST_MONEY * CENTS ? all : undefined;
}

/** Writes cents as the person would write them. */
export function amountText(cents: number): string {
  const digits = cents % CENTS === 0 ? 0 : 2;
  return new Intl.NumberFormat("en-US", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(cents / CENTS);
}

/** The parts of a salary while the person fills them. The app never supposes whether it is before or after taxes. */
export interface Pay {
  readonly amount: string;
  readonly currency: string;
  readonly period: Period;
  readonly basis: Basis | "";
}

/** How a country usually says a salary. A proposal that the person sees and changes. */
const HABITS: Readonly<Record<string, Pick<Pay, "currency" | "period">>> = {
  MX: { currency: "MXN", period: "month" },
  US: { currency: "USD", period: "year" },
};
const ELSEWHERE = { currency: "", period: "month" } as const;

/** The currencies that a country uses today (ISO 4217). The list of the browser also has the ones that ended. */
const IN_USE =
  "AED AFN ALL AMD AOA ARS AUD AWG AZN BAM BBD BDT BHD BIF BMD BND BOB BRL BSD BTN BWP BYN BZD CAD CDF CHF CLP CNY " +
  "COP CRC CUP CVE CZK DJF DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GNF GTQ GYD HKD HNL HTG HUF IDR " +
  "ILS INR IQD IRR ISK JMD JOD JPY KES KGS KHR KMF KPW KRW KWD KYD KZT LAK LBP LKR LRD LSL LYD MAD MDL MGA MKD MMK " +
  "MNT MOP MRU MUR MVR MWK MXN MYR MZN NAD NGN NIO NOK NPR NZD OMR PAB PEN PGK PHP PKR PLN PYG QAR RON RSD RUB RWF " +
  "SAR SBD SCR SDG SEK SGD SHP SLE SOS SRD SSP STN SYP SZL THB TJS TMT TND TOP TRY TTD TWD TZS UAH UGX USD UYU UZS " +
  "VES VND VUV WST XAF XCD XCG XOF XPF YER ZAR ZMW ZWG";

/** The currencies to choose from: first those of the regions that the app knows, then the other ones by code. */
export function currenciesFor(chosen: string): readonly string[] {
  const usual = Object.values(HABITS).map(({ currency }) => currency);
  // A saved salary can have a currency that ended meanwhile.
  const kept = chosen === "" ? [] : [chosen];
  return [...new Set([...usual, ...IN_USE.split(" "), ...kept])];
}

/** The parts of a saved salary, or the ones that a country usually has. */
export function payOf(value: Answer | null, country: string | null): Pay {
  if (value?.is !== "salary") return { amount: "", basis: "", ...(HABITS[country ?? ""] ?? ELSEWHERE) };
  const { cents, currency, period, basis } = value;
  return { amount: amountText(cents), currency, period, basis };
}

/** The salary, when all its parts are there. */
export function salaryOf({ amount, currency, period, basis }: Pay): Answer | undefined {
  const cents = centsOf(amount);
  if (cents === undefined || basis === "" || !/^[A-Z]{3}$/u.test(currency)) return undefined;
  return { is: "salary", cents, currency, period, basis };
}

/** Whether two answers are the same, so that leaving a field without a change stores nothing. */
export function isSameAnswer(one: Answer | null, other: Answer): boolean {
  return JSON.stringify(sorted(one)) === JSON.stringify(sorted(other));
}

function sorted(answer: Answer | null): [string, unknown][] {
  return Object.entries(answer ?? {}).sort(([one], [other]) => one.localeCompare(other));
}
