import { expect, test } from "vitest";
import { Steps } from "$lib/app/steps.svelte";
import { CoreError, type Backend, type HelpAsk, type HelpProposal, type HelpStep } from "$lib/backend";
import { HelpStore } from "./help.svelte";

const REWORD: HelpAsk = { task: "reword", job: "j1", facts: [] };
const proposal = (id: string, after = "Served 40 people a day"): HelpProposal => ({
  spot: { kind: "fact", id, language: "en" },
  before: "Served people",
  after,
  marks: [],
  facts: [id],
});

/** A store with a core that gives fixed proposals, and the requests that the core forgot. */
function begin(core: Partial<Backend>): { store: HelpStore; ended: string[] } {
  const ended: string[] = [];
  let count = 0;
  const store = new HelpStore(new Steps());
  // The store asks the core for nothing else.
  store.start({
    askHelp: (ask: HelpAsk) =>
      Promise.resolve({ id: `r${String(++count)}`, task: ask.task, text: "Copy me", is_cut: false }),
    endHelp: (id: string) => {
      ended.push(id);
      return Promise.resolve();
    },
    ...core,
  } as unknown as Backend);
  return { store, ended };
}

test("an answer without anything new stays in its window and says so", async () => {
  const { store, ended } = begin({ readHelp: () => Promise.resolve([]) });
  await store.ask(REWORD, "en");
  expect(await store.read("{}")).toBe(false);
  expect(store.request?.trouble).toBe("nothing");
  store.close();
  expect(ended).toEqual(["r1"]);
});

test("a newer proposal takes the place of an older one, and the core forgets a request without proposals", async () => {
  const answers = [[proposal("f1"), proposal("f2")], [proposal("f1", "Served 50 people")]];
  const { store, ended } = begin({ readHelp: () => Promise.resolve(answers.shift() ?? []) });
  await store.ask(REWORD, "en");
  await store.read("first");
  await store.ask(REWORD, "en");
  await store.read("second");
  expect(store.of("reword", "j1").map(({ text }) => text)).toEqual([
    "Served 40 people a day",
    "Served 50 people",
  ]);
  expect(store.of("reword", "j2")).toEqual([]);
  // The first request still has a proposal on the page.
  expect(ended).toEqual([]);
  store.leave(store.offers);
  expect(ended).toEqual(["r1", "r2"]);
});

test("the marks are those of the words that stand there now", async () => {
  const waiting: (() => void)[] = [];
  const { store } = begin({
    readHelp: () => Promise.resolve([proposal("f1")]),
    lookHelp: (_id: string, _index: number, text: string) =>
      new Promise((resolve) => {
        waiting.push(() => {
          resolve(text === "Led" ? [{ start: 0, end: 3, kind: "stronger" }] : []);
        });
      }),
  });
  await store.ask(REWORD, "en");
  await store.read("answer");
  const [offer] = store.offers;
  if (!offer) throw new Error("there is no proposal");
  const writes = [store.write(offer, "Led"), store.write(offer, "Helped")];
  // The older question gets its answer last.
  waiting.toReversed().forEach((answer) => {
    answer();
  });
  await Promise.all(writes);
  expect(offer.text).toBe("Helped");
  expect(offer.marks).toEqual([]);
});

test("a proposal that the core does not take stays, with the reason", async () => {
  const marked: HelpStep = { marks: [{ start: 7, end: 9, kind: "number" }], moved: null };
  const steps: (() => Promise<HelpStep>)[] = [
    () => Promise.resolve(marked),
    () => Promise.reject(new CoreError({ kind: "help", detail: "old" })),
  ];
  const { store } = begin({
    readHelp: () => Promise.resolve([proposal("f1")]),
    useHelp: () => steps.shift()?.() ?? Promise.resolve(marked),
  });
  await store.ask(REWORD, "en");
  await store.read("answer");
  const [offer] = store.offers;
  if (!offer) throw new Error("there is no proposal");
  await store.use(offer);
  expect(offer.marks).toEqual(marked.marks);
  expect(await store.use(offer)).toBe(false);
  expect(offer.trouble).toBe("old");
  expect(store.offers).toEqual([offer]);
});

test("a sending ends with proposals, with a reason, or with nothing when the person stops it", async () => {
  const ends: (() => Promise<HelpProposal[]>)[] = [
    () => Promise.reject(new CoreError({ kind: "server", detail: { why: "stopped" } })),
    () => Promise.reject(new CoreError({ kind: "server", detail: { why: "key" } })),
    () => Promise.reject(new CoreError({ kind: "help", detail: "wrong_form" })),
    () => Promise.reject(new CoreError({ kind: "help", detail: "old" })),
    () => Promise.resolve([]),
    () => Promise.resolve([proposal("f1")]),
  ];
  const { store } = begin({ sendHelp: () => ends.shift()?.() ?? Promise.resolve([]) });
  await store.ask(REWORD, "en");
  const seen: unknown[] = [];
  for (let count = ends.length; count > 0; count -= 1) {
    await store.send("https://models.example/v1", "good");
    const { request } = store;
    seen.push(request?.refusal ?? request?.trouble);
  }
  expect(seen).toEqual([undefined, { why: "key" }, "no_answer", "old", "no_answer", undefined]);
  expect(store.offers).toHaveLength(1);
});
