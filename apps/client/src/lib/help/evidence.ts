import type { Language, Profile, Words } from "$lib/backend";

/** A text in the language of a document, or in the other one. */
const inWords = (texts: Words, language: Language): string => texts[language] ?? texts.es ?? texts.en ?? "";

/** The words of a fact or of an introduction. Something that is not there any more says nothing. */
export function wordsOf(profile: Profile, id: string, language: Language): string {
  const facts = [...profile.entries.flatMap((entry) => entry.facts), ...profile.facts];
  const thing = [...facts, ...profile.introductions].find((one) => one.id === id);
  return thing ? inWords(thing.words, language) : "";
}

/** The job or study of a fact, if it has one. */
export function entryOf(profile: Profile, id: string): string | undefined {
  return profile.entries.find(({ facts }) => facts.some((fact) => fact.id === id))?.id;
}

/** The confirmed jobs and studies. A new fact in one that is not confirmed would support nothing. */
export function entriesOf(
  profile: Profile,
  language: Language,
): { readonly id: string; readonly kind: "entry"; readonly text: string }[] {
  return profile.entries
    .filter(({ state }) => state === "confirmed")
    .map(({ id, role, organization }) => ({
      id,
      kind: "entry",
      text: [inWords(role, language), organization].filter(Boolean).join(", "),
    }));
}
