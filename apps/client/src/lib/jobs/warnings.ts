import { SCAM_SIGNS, type JobView, type JobWarning, type ScamSign } from "$lib/backend";
import type { Texts } from "$lib/texts/en";

/** Whether scams ask for it. The other signs limit who can apply. */
export function isOfScams(sign: JobWarning["sign"]): sign is ScamSign {
  return SCAM_SIGNS.some((one) => one === sign);
}

/**
 * Says why the person should know about the words of a sign. For a limit it cites the law only where the app knows it,
 * and it never says that the employer breaks it.
 */
export function reasonOf(
  t: Texts["jobs"]["warnings"],
  sign: JobWarning["sign"],
  region: JobView["region"],
): string {
  if (isOfScams(sign)) return t.reasons[sign];
  return region === null ? t.limit : t.laws[region][sign];
}
