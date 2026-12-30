/** Limits of the data that a page has for search engines. A page can say anything there. */
const MOST_SCRIPTS = 50;
const LONGEST_SCRIPT = 500_000;
const MOST_THINGS = 1_000;
/** The longest text of a field. It matches `LONGEST_FIELD` in `lg-jobs`. */
const LONGEST_FIELD = 300;

/** What a page says about its job, in the format `JobPosting` of schema.org. An empty text is unknown. */
export interface Posting {
  readonly title: string;
  readonly company: string;
  readonly place: string;
  readonly salary: string;
  readonly contract: string;
  readonly posted: string;
  /** HTML of the page. */
  readonly description: string;
}

type Thing = Readonly<Record<string, unknown>>;

/** Words for the codes of the format, in the languages of the app. */
interface Words {
  readonly remote: string;
  readonly contracts: Readonly<Record<string, string>>;
  readonly units: Readonly<Record<string, string>>;
}
const WORDS: Readonly<Record<"en" | "es", Words>> = {
  en: {
    remote: "Remote",
    contracts: {
      FULL_TIME: "Full time",
      PART_TIME: "Part time",
      CONTRACTOR: "Contractor",
      TEMPORARY: "Temporary",
      INTERN: "Internship",
      VOLUNTEER: "Volunteer",
      PER_DIEM: "Per day",
    },
    units: { HOUR: "hour", DAY: "day", WEEK: "week", MONTH: "month", YEAR: "year" },
  },
  es: {
    remote: "Remoto",
    contracts: {
      FULL_TIME: "Tiempo completo",
      PART_TIME: "Medio tiempo",
      CONTRACTOR: "Por contrato",
      TEMPORARY: "Temporal",
      INTERN: "Prácticas",
      VOLUNTEER: "Voluntariado",
      PER_DIEM: "Por día",
    },
    units: { HOUR: "hora", DAY: "día", WEEK: "semana", MONTH: "mes", YEAR: "año" },
  },
};

const isThing = (value: unknown): value is Thing =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** One value or a list of them, as the format allows for every field. */
const listOf = (value: unknown): readonly unknown[] => {
  if (Array.isArray(value)) return value;
  return value === undefined || value === null ? [] : [value];
};

/** A short text on one line. A text that is too long is not a name, so it is unknown. */
function short(value: unknown): string {
  if (typeof value !== "string") return "";
  const text = value.replaceAll(/\s+/gu, " ").trim();
  return text.length > LONGEST_FIELD ? "" : text;
}

/** A name that is a text, or the field `name` of a thing. */
const nameOf = (value: unknown): string => short(isThing(value) ? value["name"] : value);

/** Joins the known texts, each one once. */
function join(texts: readonly string[], sign: string): string {
  return short([...new Set(texts.filter((text) => text !== ""))].join(sign));
}

function countryOf(value: unknown, language: string): string {
  const name = nameOf(value);
  if (!/^[A-Z]{2}$/u.test(name)) return name;
  return new Intl.DisplayNames([language], { type: "region", fallback: "code" }).of(name) ?? name;
}

function placeOf(thing: Thing, language: string, words: Words): string {
  const places = listOf(thing["jobLocation"]).map((place) => {
    const address = isThing(place) ? place["address"] : place;
    if (!isThing(address)) return short(address);
    const parts = [address["addressLocality"], address["addressRegion"]].map(nameOf);
    return join([...parts, countryOf(address["addressCountry"], language)], ", ");
  });
  if (!listOf(thing["jobLocationType"]).includes("TELECOMMUTE")) return join(places, "; ");
  const limits = listOf(thing["applicantLocationRequirements"]).map((place) => countryOf(place, language));
  return join([words.remote, ...places, ...limits], "; ");
}

/** An amount above zero. Pages write a zero when they do not want to say it. */
function amountOf(value: unknown): number | undefined {
  const amount = typeof value === "string" && value.trim() !== "" ? Number(value) : value;
  return typeof amount === "number" && Number.isFinite(amount) && amount > 0 ? amount : undefined;
}

/** An amount as Mexico and English write it, with cents only when it has them. The app writes the same. */
const written = (amount: number): string =>
  amount.toLocaleString("en-US", {
    minimumFractionDigits: Number.isInteger(amount) ? 0 : 2,
    maximumFractionDigits: 2,
  });

function salaryOf(value: unknown, words: Words): string {
  if (!isThing(value)) return typeof value === "string" ? short(value) : "";
  const inner = value["value"];
  const range = isThing(inner) ? inner : value;
  const amountsOf = (names: readonly string[]): readonly string[] =>
    names
      .map((name) => amountOf(range[name]))
      .filter((amount) => amount !== undefined)
      .map(written);
  const limits = amountsOf(["minValue", "maxValue"]);
  const known = limits.length > 0 ? limits : amountsOf(["value"]);
  if (known.length === 0) return "";
  const currency = short(value["currency"]);
  const unit = words.units[short(range["unitText"] ?? value["unitText"]).toUpperCase()];
  return short([join(known, " - "), currency, unit && `/ ${unit}`].filter(Boolean).join(" "));
}

function contractOf(value: unknown, words: Words): string {
  const known = listOf(value).map((one) => {
    const text = short(one);
    const code = text.toUpperCase().replaceAll(/[\s-]+/gu, "_");
    // An unknown code is not a word of the page.
    return words.contracts[code] ?? (/^[A-Z_]+$/u.test(text) ? "" : text);
  });
  return join(known, ", ");
}

/** The day of a date with or without its time, or an empty text. */
function dayOf(value: unknown): string {
  const day = /^\d{4}-\d{2}-\d{2}(?=$|[T ])/u.exec(short(value))?.[0];
  if (day === undefined) return "";
  const date = new Date(day);
  // Some browsers read the last day of February as a day of March.
  return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(day) ? day : "";
}

/** The jobs of the data, which can be one thing, a list, or a graph of things. */
function jobsOf(scripts: readonly string[]): readonly Thing[] {
  const jobs: Thing[] = [];
  const waiting: unknown[] = [];
  for (const script of scripts.slice(0, MOST_SCRIPTS)) {
    if (script.length > LONGEST_SCRIPT) continue;
    try {
      waiting.push(JSON.parse(script));
    } catch {
      // Damaged data of a page is like no data: the text of the page is there.
    }
  }
  for (let read = 0; waiting.length > 0 && read < MOST_THINGS; read += 1) {
    const value = waiting.pop();
    if (Array.isArray(value)) waiting.push(...(value as readonly unknown[]).slice(0, MOST_THINGS));
    if (!isThing(value)) continue;
    if (
      listOf(value["@type"]).some((type) => type === "JobPosting" || type === "https://schema.org/JobPosting")
    ) {
      jobs.push(value);
    }
    if (value["@graph"] !== undefined) waiting.push(value["@graph"]);
  }
  return jobs;
}

/**
 * Reads the job that a page describes in its data. A page with several jobs is a list, and has none.
 *
 * @param scripts - The texts of the data, as the page has them.
 * @param language - The language of the page, for the words of the codes.
 */
export function readPosting(scripts: readonly string[], language: string): Posting | undefined {
  const found = jobsOf(scripts).map((thing) => JSON.stringify(thing));
  const [only, ...others] = new Set(found);
  if (only === undefined || others.length > 0) return undefined;
  const thing = JSON.parse(only) as Thing;
  const spoken = language.toLowerCase().startsWith("es") ? "es" : "en";
  const words = WORDS[spoken];
  const description = thing["description"];
  return {
    title: short(thing["title"]),
    company: nameOf(listOf(thing["hiringOrganization"])[0]),
    place: placeOf(thing, spoken, words),
    salary: salaryOf(listOf(thing["baseSalary"])[0], words),
    contract: contractOf(thing["employmentType"], words),
    posted: dayOf(thing["datePosted"]),
    description: typeof description === "string" ? description : "",
  };
}
