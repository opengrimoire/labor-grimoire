import { expect, test, vi } from "vitest";
import VIEW from "../../../../../fixtures/boundary/profile-view.json";
import { CoreError, type Backend, type Change, type ProfileView } from "$lib/backend";
import { preferences } from "$lib/app/preferences.svelte";
import { profileView } from "$lib/backend/profile";
import { Sheet } from "./sheet.svelte";
import { ProfileStore, type Wish } from "./store.svelte";

const view = profileView(VIEW, "profile");

function named(name: string): ProfileView {
  const { profile } = view.dossier;
  return {
    ...view,
    dossier: { ...view.dossier, profile: { ...profile, person: { ...profile.person, name } } },
  };
}

const name =
  (text: string): Wish =>
  () => [{ change: "write_detail", detail: "name", text }];

/** A core that answers only when the test says so, and remembers what it was asked. */
class SlowCore {
  readonly asked: string[] = [];
  readonly #answers: ((answer: () => ProfileView) => void)[] = [];

  readonly backend = {
    profile: () => Promise.resolve(view),
    change: (changes: readonly Change[]) => this.#ask(JSON.stringify(changes)),
    undo: async () => ({
      view: await this.#ask("undo"),
      job: null,
      applications: [],
      library: false,
      companies: false,
    }),
    redo: async () => ({
      view: await this.#ask("redo"),
      job: null,
      applications: [],
      library: false,
      companies: false,
    }),
  } as unknown as Backend;

  async answer(answer: () => ProfileView): Promise<void> {
    await vi.waitFor(() => {
      expect(this.#answers).not.toHaveLength(0);
    });
    this.#answers.shift()?.(answer);
  }

  #ask(what: string): Promise<ProfileView> {
    this.asked.push(what);
    return new Promise((resolve) => {
      this.#answers.push((answer) => {
        resolve(Promise.resolve().then(answer));
      });
    });
  }
}

async function start(): Promise<{ core: SlowCore; store: ProfileStore }> {
  const core = new SlowCore();
  const store = new ProfileStore();
  await store.load(core.backend);
  return { core, store };
}

test("while the core works, only the newest text of a field waits, and undo comes after it", async () => {
  const { core, store } = await start();
  const steps = ["L", "Lu", "Luc", "Lucía"].map((text) => store.change(name(text), "name-1"));
  const undone = store.steps.undo();
  await core.answer(() => named("L"));
  await core.answer(() => named("Lucía"));
  await core.answer(() => named(""));
  expect(await Promise.all([...steps, undone])).toEqual([true, true, true, true, true]);
  expect(core.asked.map((asked) => /"text":"(.*?)"/u.exec(asked)?.[1] ?? asked)).toEqual([
    "L",
    "Lucía",
    "undo",
  ]);
  expect(store.view?.dossier.profile.person.name).toBe("");
  expect(store.steps.turn).toBe(1);
});

test("a wish sees the profile that the step before it left", async () => {
  const { core, store } = await start();
  const seen: string[] = [];
  void store.change(name("Ana"));
  const last = store.change(({ person }) => {
    seen.push(person.name);
    return [];
  });
  await core.answer(() => named("Ana"));
  expect(await last).toBe(true);
  expect(seen).toEqual(["Ana"]);
  expect(core.asked).toHaveLength(1);
});

test("a full disk is said until a change is stored again", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const { core, store } = await start();
  const failed = store.change(name("Ana"));
  await core.answer(() => {
    throw new CoreError({ kind: "not_kept", detail: "full" });
  });
  expect(await failed).toBe(false);
  expect([preferences.notKept, store.steps.hasFailed]).toEqual(["full", false]);
  expect(store.view).toBe(view);
  const stored = store.change(name("Ana"));
  await core.answer(() => named("Ana"));
  expect(await stored).toBe(true);
  expect(preferences.notKept).toBeNull();
});

test("a file is read while the person writes, and the page then shows both", async () => {
  const { core, store } = await start();
  const latest = named("Ana");
  let isRead: (answer: { view: ProfileView; review: string }) => void = () => undefined;
  core.backend.receive = () =>
    new Promise((resolve) => {
      isRead = resolve;
    });
  core.backend.profile = () => Promise.resolve(latest);
  const received = store.receive("cv.txt", "");
  const written = store.change(name("Ana"));
  // The answer about the file was made before the core stored the name.
  isRead({ view: named(""), review: "review-1" });
  await core.answer(() => latest);
  expect(await Promise.all([written, received])).toEqual([true, true]);
  expect(store.view).toBe(latest);
  expect(store.steps.turn).toBe(0);
});

test("a file without anything new, or that cannot be read, leaves the page as it is", async () => {
  const { core, store } = await start();
  core.backend.receive = () => Promise.resolve({ view: named("Ana"), review: null });
  expect(await store.receive("cv.txt", "")).toBe(false);
  const damaged = new CoreError({ kind: "file", detail: "damaged" });
  core.backend.receive = () => Promise.reject(damaged);
  await expect(store.receive("cv.pdf", "")).rejects.toBe(damaged);
  expect(store.view).toBe(view);
  expect(store.steps.hasFailed).toBe(false);
});

test("only a profile without anything in it has not started, and undo does not take that back", async () => {
  const { profile } = view.dossier;
  const person = Object.fromEntries(
    Object.keys(profile.person).map((key) => [key, key === "links" ? [] : ""]),
  );
  const empty = {
    ...view,
    dossier: {
      reviews: [],
      profile: { ...profile, person, introductions: [], entries: [], facts: [] },
    },
  } as unknown as ProfileView;
  const core = new SlowCore();
  core.backend.profile = () => Promise.resolve(empty);
  const store = new ProfileStore();
  await store.load(core.backend);
  expect(store.hasStarted).toBe(false);
  void store.change(name("Ana"));
  const undone = store.steps.undo();
  await core.answer(() => named("Ana"));
  await core.answer(() => empty);
  await undone;
  expect(store.hasStarted).toBe(true);
});

const isFull = (): ProfileView => {
  throw new CoreError({ kind: "not_kept", detail: "full" });
};
const textsOf = (core: SlowCore): string[] =>
  core.asked.map((asked) => /"text":"(.*?)"/u.exec(asked)?.[1] ?? asked);

test("a text that the full disk refused is stored before the next one, and the warning stays until then", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const { core, store } = await start();
  const first = store.change(name("A"), "name-1");
  await core.answer(isFull);
  const longer = store.change(name("Ana"), "name-1");
  await core.answer(isFull);
  expect(await Promise.all([store.steps.rest(), core.answer(isFull)])).toEqual([false, undefined]);
  expect([preferences.notKept, store.view, store.steps.canUndo]).toEqual(["full", view, true]);
  // A click does not wait for a free disk.
  const click = store.change(name("click"));
  await core.answer(isFull);
  expect(await click).toBe(false);
  const other = store.change(name("Lima"), "place-1");
  await core.answer(() => named("Ana"));
  await core.answer(isFull);
  await vi.waitFor(() => {
    expect(store.view?.dossier.profile.person.name).toBe("Ana");
  });
  expect(await Promise.all([first, longer])).toEqual([true, true]);
  await vi.waitFor(() => {
    expect(preferences.notKept).toBe("full");
  });
  const rest = store.steps.rest();
  await core.answer(() => named("Lima"));
  expect(await Promise.all([rest, other])).toEqual([true, true]);
  expect(textsOf(core)).toEqual(["A", "Ana", "Ana", "Ana", "Ana", "Lima", "Lima"]);
  expect(preferences.notKept).toBeNull();
});

test("undo first takes back a text that is not stored", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const { core, store } = await start();
  const failed = store.change(name("Ana"), "name-1");
  await core.answer(isFull);
  const undone = store.steps.undo();
  expect(await Promise.all([failed, undone])).toEqual([false, true]);
  expect([store.steps.turn, core.asked.length]).toEqual([1, 1]);
  expect(await store.steps.rest()).toBe(true);
});

test("the start and the end of a job do not replace each other while they wait", async () => {
  const { core, store } = await start();
  const sheet = new Sheet(store);
  const [entry] = view.dossier.profile.entries;
  if (!entry) throw new Error("the example has no entry");
  void store.change(name("Ana"));
  void sheet.writeDates(entry.id, { start: "2019" });
  const last = sheet.writeDates(entry.id, { end: "2020" });
  await core.answer(() => view);
  await core.answer(() => view);
  await core.answer(() => view);
  expect(await last).toBe(true);
  expect(core.asked.slice(1).map((asked) => JSON.parse(asked) as unknown)).toEqual([
    [expect.objectContaining({ id: entry.id, start: "2019" })],
    [expect.objectContaining({ id: entry.id, end: "2020" })],
  ]);
});
