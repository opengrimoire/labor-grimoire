import { expect, test, vi } from "vitest";
import SHEET from "../../../../../fixtures/boundary/sheet-view.json";
import TODAY from "../../../../../fixtures/boundary/today-view.json";
import { CoreError, type Backend, type FormField, type TodayView, type Waiting } from "$lib/backend";
import { sheetView, todayView } from "$lib/backend/forms";
import { TodayStore } from "./store.svelte";

const sheet = sheetView(SHEET, "sheet");
const sample = todayView(TODAY, "today");
const possible = { can_undo: true, can_redo: false };

function first<T>(all: readonly T[]): T {
  const [one] = all;
  if (one === undefined) throw new Error("the fixture is empty");
  return one;
}

const ready = first(sheet.fields.filter(({ state }) => state.is === "ready"));

function question(key: string, ...asking: string[]): Waiting {
  const waiting = first(sample.questions);
  return {
    ...waiting,
    field: { ...waiting.field, key },
    targets: asking.map((job) => ({ job, key })),
  };
}

/** A core where a test says what waits. A question that waits no more has an answer in its job. */
function start(...questions: Waiting[]): {
  store: TodayStore;
  now: { questions: Waiting[]; gone: string[] };
  read: ReturnType<typeof vi.fn<() => Promise<TodayView>>>;
} {
  const now = { questions, gone: [] as string[] };
  const read = vi.fn(() =>
    Promise.resolve({ questions: now.questions, letters: [], failed: [], ready: [], again: [], ...possible }),
  );
  const answered = (key: string): FormField => ({ ...ready, key });
  const core = {
    today: read,
    sheet: (id: string) =>
      now.gone.includes(id)
        ? Promise.reject(new CoreError({ kind: "no_job" }))
        : Promise.resolve({ ...sheet, id, fields: ["pay", "start", "travel"].map(answered) }),
    reply: (targets: Waiting["targets"]) => {
      now.questions = now.questions.filter(({ field }) => field.key !== targets[0]?.key);
      return Promise.resolve({ jobs: [], ...possible });
    },
  };
  const store = new TodayStore();
  store.start(core as unknown as Backend);
  store.steps.start(core as unknown as Backend, possible);
  return { store, now, read };
}

const shown = (store: TodayStore): [string, string][] =>
  store.questions.map(({ waiting: { field } }) => [field.key, field.state.is]);

test("an answered question keeps its place until the person leaves the page", async () => {
  const pay = question("pay", "j1", "j2");
  const { store } = start(pay, question("start", "j1"));
  await store.enter();
  const names = store.questions.map(({ id }) => id);
  await store.reply(pay, { reply: "accept" });
  expect(shown(store)).toEqual([
    ["pay", "ready"],
    ["start", "open"],
  ]);
  expect(store.questions.map(({ id }) => id)).toEqual(names);
  expect(store.count).toBe(1);

  store.leave();
  await store.enter();
  expect(shown(store)).toEqual([["start", "open"]]);
});

test("a question is the same one when another application asks it too", async () => {
  const { store, now } = start(question("pay", "j1"));
  await store.enter();
  const names = store.questions.map(({ id }) => id);
  now.questions = [question("travel", "j3"), question("pay", "j3", "j1")];
  await store.load();
  expect(shown(store).map(([key]) => key)).toEqual(["pay", "travel"]);
  expect(store.questions[0]?.id).toBe(names[0]);
  expect(store.questions[0]?.waiting.targets).toHaveLength(2);
});

test("the questions of a deleted job go away with it", async () => {
  const { store, now } = start(question("pay", "j1"), question("start", "j2"));
  await store.enter();
  now.questions = [question("start", "j2")];
  now.gone = ["j1"];
  await store.load();
  expect(shown(store)).toEqual([["start", "open"]]);
  expect(store.isUnread).toBe(false);
});

test("many changes in a row are one read, and a failed read says so", async () => {
  vi.useFakeTimers();
  try {
    const { store, read } = start(question("pay", "j1"));
    for (const change of [1, 2, 3]) store.follow(change);
    store.follow(3);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(read).toHaveBeenCalledTimes(1);
    expect(store.count).toBe(1);

    read.mockRejectedValueOnce(new CoreError({ kind: "reader", detail: "" }));
    await store.load();
    expect(store.isUnread).toBe(true);
    expect(store.count).toBe(1);
  } finally {
    vi.useRealTimers();
  }
});
