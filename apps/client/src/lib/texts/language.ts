import { type Language, LANGUAGES } from "$lib/backend/profile";

/** Returns the first language of the system that the app has, or English. */
export function systemLanguage(preferred: readonly string[] = navigator.languages): Language {
  const codes = preferred.map((tag) => tag.split("-", 1)[0]);
  return codes.flatMap((code) => LANGUAGES.filter((language) => language === code))[0] ?? "en";
}
