import type { Browser } from "./messages";

/** The names that the browsers have for themselves. A browser of another maker also says that it is Chromium. */
const NAMES: readonly (readonly [string, Browser])[] = [
  ["Google Chrome", "chrome"],
  ["Brave", "brave"],
  ["Microsoft Edge", "edge"],
];

const CHROMIUM = "Chromium";
/** Chromium has its own name and one that means nothing, so that sites do not depend on the list. */
const NAMES_OF_CHROMIUM = 2;

function brandsOf(data: unknown): readonly string[] {
  if (typeof data !== "object" || data === null || !("brands" in data) || !Array.isArray(data.brands))
    return [];
  return data.brands.flatMap((one: unknown) =>
    typeof one === "object" && one !== null && "brand" in one && typeof one.brand === "string"
      ? [one.brand]
      : [],
  );
}

/** Says which browser this is, or nothing when the app has no name for it. */
export function browserOf(data: unknown): Browser | null {
  const brands = brandsOf(data);
  const found = NAMES.find(([name]) => brands.includes(name));
  if (found) return found[1];
  return brands.includes(CHROMIUM) && brands.length <= NAMES_OF_CHROMIUM ? "chromium" : null;
}
