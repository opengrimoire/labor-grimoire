import { expect, test } from "vitest";
import LETTER from "../../../../../fixtures/boundary/letter-view.json";
import type { Backend, LetterPart, LetterView, Moved } from "$lib/backend";
import { letterView } from "$lib/backend/letter";
import { Steps } from "$lib/app/steps.svelte";
import { actionsOf, missingOf } from "./letter";
import { LetterStore } from "./letter.svelte";

const ready = letterView(LETTER, "letter");
const part = (one: Partial<LetterPart>): LetterPart => ({
  place: "opening",
  text: "Soy puntual.",
  language: "es",
  from: { is: "here" },
  trouble: null,
  ...one,
});
const unready = (...parts: LetterPart[]): LetterView => ({ ...ready, ready: null, facts: [], parts });

test("a letter first needs the reason of the person, and then words that can go out", () => {
  const foreign = part({ trouble: "language" });
  expect(missingOf(ready)).toBeUndefined();
  expect(missingOf(unready(foreign, part({ place: "why", text: "" })))).toBe("why");
  expect(missingOf(unready(foreign, part({ place: "why" })))).toBe("language");
});

test("only an opening or a closing of this letter can be kept for other ones", () => {
  expect(actionsOf(part({}))).toEqual(["keep", "remove"]);
  expect(actionsOf(part({ from: { is: "kept", id: "p1" } }))).toEqual(["remove"]);
  expect(actionsOf(part({ trouble: "language" }))).toEqual(["remove"]);
  expect(actionsOf(part({ place: "why" }))).toEqual(["remove"]);
  expect(actionsOf(part({ place: "greeting" }))).toEqual(["usual"]);
  expect(actionsOf(part({ place: "greeting", from: { is: "usual" } }))).toEqual([]);
});

test("an undo of this letter reads it again before the fields show it, and one of another job does not", async () => {
  const reads: string[] = [];
  const letter = (id: string): Promise<LetterView> => {
    reads.push(id);
    return Promise.resolve(ready);
  };
  const steps = new Steps();
  const store = new LetterStore(steps);
  // The store asks the core for nothing else.
  store.start({ letter } as unknown as Backend);
  await store.show("j1");
  const moved = (one: Partial<Moved>): Moved =>
    ({ job: null, library: false, applications: [], ...one }) as unknown as Moved;
  await steps.tell(moved({ applications: ["j2"] }));
  expect(reads).toEqual(["j1"]);
  await steps.tell(moved({ applications: ["j1"] }));
  await steps.tell(moved({ library: true }));
  expect(reads).toEqual(["j1", "j1", "j1"]);
  store.close();
  await steps.tell(moved({ library: true }));
  expect(reads).toHaveLength(3);
});
