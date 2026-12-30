import { expect, test } from "vitest";
import JOURNAL from "../../../../../fixtures/boundary/journal-view.json";
import type { Backend, JournalView, Moved } from "$lib/backend";
import { journalView } from "$lib/backend/journal";
import { Steps } from "$lib/app/steps.svelte";
import { JournalStore } from "./journal.svelte";

const NOTES = journalView(JOURNAL, "journal");

test("an undo of these notes reads them again, and one of another job does not", async () => {
  const reads: string[] = [];
  const journal = (id: string): Promise<JournalView> => {
    reads.push(id);
    return Promise.resolve(NOTES);
  };
  const steps = new Steps();
  const store = new JournalStore(steps);
  // The store asks the core for nothing else.
  store.start({ journal } as unknown as Backend);
  await store.show("j1");
  expect(store.view).toEqual(NOTES);
  const moved = (applications: readonly string[]): Moved =>
    ({ job: null, library: false, applications }) as unknown as Moved;
  await steps.tell(moved(["j2"]));
  expect(reads).toEqual(["j1"]);
  await steps.tell(moved(["j1"]));
  expect(reads).toEqual(["j1", "j1"]);
  store.close();
  await steps.tell(moved(["j1"]));
  expect(reads).toHaveLength(2);
});
