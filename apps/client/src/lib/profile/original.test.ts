import { expect, test } from "vitest";
import VIEW from "../../../../../fixtures/boundary/profile-view.json";
import type { Backend, ProfileView, Review } from "$lib/backend";
import { profileView } from "$lib/backend/profile";
import { Original } from "./original.svelte";
import { ProfileStore } from "./store.svelte";

const view = profileView(VIEW, "profile");
const [first] = view.dossier.reviews;
if (!first) throw new Error("the example has no review");
/** A later file, where the job is in two lines and one of its facts in one of them. */
const second: Review = {
  ...first,
  id: "r2",
  name: "cv-2.pdf",
  sources: { e1: [0, 1], f2: [1] },
  unsure_names: [],
  open: [],
};

const withReviews = (reviews: readonly Review[]): ProfileView => ({
  ...view,
  dossier: { ...view.dossier, reviews: [...reviews] },
});

/** The files of a profile, and a function that changes them as the core would. */
async function start(
  reviews: readonly Review[],
): Promise<{ original: Original; become: (next: readonly Review[]) => Promise<void> }> {
  let now = withReviews(reviews);
  const backend = {
    profile: () => Promise.resolve(now),
    undo: () => Promise.resolve({ view: now, job: null, applications: [], library: false, companies: false }),
  } as unknown as Backend;
  const store = new ProfileStore();
  await store.load(backend);
  const become = async (next: readonly Review[]): Promise<void> => {
    now = withReviews(next);
    await store.steps.undo();
  };
  return { original: new Original(store), become };
}

test("the file with the selected thing is on the screen, and its lines are marked", async () => {
  const { original } = await start([first, second]);
  expect(original.shown?.id).toBe("r2");
  original.visit("f1");
  expect(original.shown?.id).toBe("r1");
  expect(original.marks).toEqual([2]);
  original.visit("e1");
  expect(original.shown?.id).toBe("r1");
  original.visit("nothing-says-this");
  expect(original.marks).toEqual([]);
});

test("a new file shows itself, also when the person hid or chose another one", async () => {
  const { original, become } = await start([first]);
  original.toggle();
  expect(original.isOpen).toBe(false);
  original.choose("r1");
  await become([first, second]);
  expect(original.isOpen).toBe(true);
  expect(original.shown?.id).toBe("r2");
});

test("a line leads to the smallest thing that comes from it", async () => {
  const { original } = await start([second]);
  expect(original.thingsAt(0)).toEqual(["e1"]);
  expect(original.thingsAt(1)).toEqual(["f2"]);
  expect(original.thingsAt(2)).toEqual([]);
});

test("each question stands where it belongs", async () => {
  const { original } = await start([first]);
  expect(original.details.map(({ matter }) => matter.id)).toEqual(["m1"]);
  expect(original.unplaced.map(({ matter }) => matter.id)).toEqual(["m2"]);
  expect(original.differences(["l2", "s1"]).map(({ matter }) => matter.id)).toEqual(["m6", "m7"]);
  expect(original.questionAt(0)?.matter.id).toBe("m1");
});

test("a position in two languages cannot change places with an organization", async () => {
  const { original } = await start([first]);
  expect(first.unsure_names).toEqual(["e1"]);
  expect(original.canSwap("e1")).toBe(false);
  expect(original.unsure).toEqual([]);
});
