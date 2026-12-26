import { expect, test } from "vitest";
import JOB from "../../../../../fixtures/boundary/job-view.json";
import LINKED from "../../../../../fixtures/boundary/linked-jobs.json";
import { CoreError, type AddedJob, type Backend, type FoundJob, type LinkedJob } from "$lib/backend";
import { jobView, linkedJob } from "$lib/backend/job";
import { Reading } from "./reading.svelte";
import { JobStore } from "./store.svelte";

const sample = jobView(JOB, "job");
const [, linked] = LINKED.links;
const found = linkedJob(linked, "found");

/** A core whose sites answer when the test says so. */
function start(): {
  reading: Reading;
  store: JobStore;
  asked: string[];
  /** Ends the oldest request that has no answer. */
  answer: (linked: LinkedJob | Error) => Promise<void>;
} {
  const asked: string[] = [];
  const open: PromiseWithResolvers<LinkedJob>[] = [];
  const saved: string[] = [];
  const core = {
    readLink: (link: string) => {
      asked.push(link);
      const request = Promise.withResolvers<LinkedJob>();
      open.push(request);
      return request.promise;
    },
    addFound: ({ address, title }: FoundJob): Promise<AddedJob> => {
      const is_new = !saved.includes(address);
      if (is_new) saved.push(address);
      const about = { ...sample.about, title, company: "", address };
      return Promise.resolve({ view: { ...sample, id: address, about }, is_new });
    },
    job: (id: string) => Promise.resolve({ ...sample, id }),
  } as unknown as Backend;
  const store = new JobStore();
  store.start(core);
  store.steps.start(core, { can_undo: false, can_redo: false });
  const reading = new Reading(store);
  reading.start(core);
  const answer = async (linked: LinkedJob | Error): Promise<void> => {
    const request = open.shift();
    if (linked instanceof Error) request?.reject(linked);
    else request?.resolve(linked);
    // The answer goes through the queue of the steps.
    await new Promise((resolve) => setTimeout(resolve));
  };
  return { reading, store, asked, answer };
}

const why = (reading: Reading): (string | undefined)[] => reading.links.map(({ end }) => end?.why);

test("a link leaves the list when its job is saved, and stays with the reason when it is not", async () => {
  const { reading, store, answer } = start();
  void reading.add(["https://a.example.com/1", "https://b.example.com/1"]);
  expect(reading.links.map(({ isReading }) => isReading)).toEqual([true, true]);
  await answer(found);
  expect(store.rows).toHaveLength(1);
  expect(reading.heard).toEqual({ name: "Panadera", end: undefined });
  await answer(new CoreError({ kind: "link", detail: { why: "forbidden", site: "LinkedIn" } }));
  expect(reading.links).toEqual([
    { link: "https://b.example.com/1", isReading: false, end: { why: "forbidden", site: "LinkedIn" } },
  ]);
});

test("a job that is saved already opens for one link, and only shows for several", async () => {
  const { reading, store, answer } = start();
  void reading.add(["https://a.example.com/1"]);
  await answer({ kind: "known", id: "j1" });
  expect(store.opened).toBe("j1");
  expect(reading.links).toEqual([]);
  store.close();
  void reading.add(["https://a.example.com/1", "https://a.example.com/2"]);
  await answer({ kind: "known", id: "j1" });
  await answer({ kind: "known", id: "j2" });
  expect(store.opened).toBeUndefined();
  expect(why(reading)).toEqual(["known", "known"]);
});

test("a page whose job is there already says it, because the person does other things by then", async () => {
  const { reading, store, answer } = start();
  void reading.add(["https://a.example.com/1"]);
  await answer(found);
  void reading.add(["https://a.example.com/other"]);
  await answer(found);
  expect(why(reading)).toEqual(["known"]);
  expect(store.opened).toBeUndefined();
  expect(store.rows).toHaveLength(1);
});

test("a link that the person takes off the list saves nothing", async () => {
  const { reading, store, answer } = start();
  void reading.add(["https://a.example.com/1"]);
  reading.remove("https://a.example.com/1");
  await answer(found);
  expect(store.rows).toBeUndefined();
  expect(reading.links).toEqual([]);
  expect(reading.heard).toBeUndefined();
});

test("few links are read at the same time, and one that failed can be tried again", async () => {
  const { reading, asked, answer } = start();
  const links = [1, 2, 3, 4, 5].map((number) => `https://a.example.com/${String(number)}`);
  void reading.add(links);
  void reading.add(links);
  expect(asked).toEqual(links.slice(0, 3));
  await answer(new CoreError({ kind: "link", detail: { why: "busy" } }));
  expect(asked).toEqual(links.slice(0, 4));
  void reading.add(links.slice(0, 1));
  expect(reading.links[0]).toMatchObject({ isReading: true, end: { why: "busy" } });
  reading.remove("https://a.example.com/5");
  for (let left = 0; left < 4; left += 1) await answer(found);
  expect(asked).toEqual([...links.slice(0, 4), "https://a.example.com/1"]);
});
