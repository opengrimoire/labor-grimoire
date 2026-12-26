import type { CvLine, CvOther, CvView } from "$lib/backend";

/** What the profile says about a requirement. `aside` is an answer that is not on this CV. */
export type Standing = "shown" | "aside" | "unclear" | "missing";

/** A line of the CV, or something of the profile that is not on it. */
export type Thing = CvLine | CvOther;

export interface Answers {
  readonly standing: Standing;
  /** How many of the facts are on this CV. */
  readonly shown: number;
  readonly facts: readonly Thing[];
  /** They have words in common with it, and only the person knows if they answer it. */
  readonly close: readonly Thing[];
  /** The person said it. Otherwise the app proposes it. */
  readonly isOwn: boolean;
}

/** Everything of the profile that is on this CV. */
export function onPage(view: CvView): ReadonlySet<string> {
  return new Set(view.lines.map(({ id }) => id));
}

/** Finds what answers each requirement that counts. */
export function answersIn(view: CvView): ReadonlyMap<string, Answers> {
  const things = new Map<string, Thing>([...view.lines, ...view.others].map((one) => [one.id, one]));
  const shownNow = onPage(view);
  const known = (ids: readonly string[]): Thing[] =>
    ids.flatMap((id) => {
      const thing = things.get(id);
      return thing ? [thing] : [];
    });
  return new Map(
    view.coverage.map(({ requirement, answer, facts, close, is_own }) => {
      const shown = facts.filter((id) => shownNow.has(id)).length;
      const standing = answer === "shown" && shown === 0 ? "aside" : answer;
      return [requirement, { standing, shown, facts: known(facts), close: known(close), isOwn: is_own }];
    }),
  );
}

/** The lines of the CV that answer a requirement. Without a fact, those that can answer it, as its note shows. */
export function linesFor(view: CvView, answers: Answers | undefined): ReadonlySet<string> {
  const shownNow = onPage(view);
  const things = answers?.facts.length ? answers.facts : (answers?.close ?? []);
  const ids = things.map(({ id }) => id);
  return new Set(ids.filter((id) => shownNow.has(id)));
}

/** The requirements that a line of the CV answers, by the same rule. */
export function answeredBy(
  view: CvView,
  answers: ReadonlyMap<string, Answers>,
  line: string,
): ReadonlySet<string> {
  return new Set([...answers].flatMap(([id, one]) => (linesFor(view, one).has(line) ? [id] : [])));
}
