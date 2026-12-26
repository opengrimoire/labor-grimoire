import { expect, test, vi } from "vitest";
import type { Backend, FindView, JobFilter, RemoteRow, RemoteSearch, RemoteView } from "$lib/backend";
import { CoreError } from "$lib/backend";
import { Steps } from "$lib/app/steps.svelte";
import { JobStore } from "$lib/jobs/store.svelte";
import { CompanyStore } from "./companies.svelte";
import { RemoteStore } from "./remote.svelte";
import { SavingStore } from "./saving.svelte";

const BOARD = "lever/casa-nube";
const company = {
  board: BOARD,
  name: "Casa Nube",
  system: "Lever",
  address: "https://jobs.lever.co/casa-nube",
  checked: null,
  trouble: null,
  waits: null,
  jobs: 0,
  new: 0,
};
const view = (part: Partial<FindView> = {}): FindView => ({
  companies: [],
  openings: [],
  count: 0,
  unknown: 0,
  countries: [],
  ...part,
});

function start(core: Partial<Backend>): CompanyStore {
  const steps = new Steps();
  steps.start(core as Backend, { can_undo: false, can_redo: false });
  const store = new CompanyStore(steps, () => "MX");
  store.start(core as Backend);
  return store;
}

test("the filter starts in the country of the person, and any country is a choice", async () => {
  const asked: JobFilter[] = [];
  const store = start({
    find: (filter) => {
      asked.push(filter);
      return Promise.resolve(view());
    },
  });
  await store.load();
  await store.choose({ country: null });
  await store.choose({ words: "panadera" });
  expect(asked.map(({ country }) => country)).toEqual(["MX", null, null]);
  expect(store.isFiltered).toBe(true);
});

test("an answer that comes after a newer one does not count", async () => {
  const open: PromiseWithResolvers<FindView>[] = [];
  const store = start({
    find: () => {
      const request = Promise.withResolvers<FindView>();
      open.push(request);
      return request.promise;
    },
  });
  const both = [store.choose({ words: "pan" }), store.choose({ words: "panadera" })];
  open[1]?.resolve(view({ count: 1 }));
  open[0]?.resolve(view({ count: 9 }));
  await Promise.all(both);
  expect(store.view?.count).toBe(1);
});

test("a slow site keeps no other step waiting", async () => {
  const site = Promise.withResolvers<undefined>();
  const store = start({
    follow: () => Promise.resolve({ can_undo: true, can_redo: false }),
    find: () => Promise.resolve(view({ companies: [company] })),
    checkCompany: async () => {
      await site.promise;
    },
  });
  expect(await store.follow(BOARD)).toBe(true);
  expect(store.reading).toEqual([BOARD]);
  expect(await store.steps.change(() => Promise.resolve(undefined))).toBe(true);
  site.resolve(undefined);
  await expect.poll(() => store.reading).toEqual([]);
});

test("too many companies is a reason, and no site is asked", async () => {
  const checked: string[] = [];
  const store = start({
    follow: () => Promise.reject(new CoreError({ kind: "too_many_companies" })),
    find: () => Promise.resolve(view()),
    checkCompany: (board) => {
      checked.push(board);
      return Promise.resolve();
    },
  });
  await store.follow(BOARD);
  expect(store.isFull).toBe(true);
  expect(checked).toEqual([]);
});

test("the filter forgets a company that the person does not follow any more", async () => {
  const store = start({ find: () => Promise.resolve(view()) });
  await store.choose({ board: BOARD });
  expect(store.chosen.board).toBeNull();
});

const job = (name: string): RemoteRow => ({
  title: name,
  company: "Casa Nube",
  salary: "",
  countries: ["MX"],
  others: 0,
  posted: null,
  address: `https://himalayas.app/companies/casa-nube/jobs/${name}`,
  job: null,
});

test("the next part follows the shown answer, asks again after a failure and repeats no job", async () => {
  const asked: RemoteSearch[] = [];
  const answers: (() => Promise<RemoteView>)[] = [
    () => Promise.resolve({ jobs: [job("a"), job("b")], is_last: false }),
    () => Promise.reject(new CoreError({ kind: "link", detail: { why: "busy" } })),
    () => Promise.resolve({ jobs: [job("b"), job("c")], is_last: true }),
  ];
  const store = new RemoteStore(() => "MX");
  store.start({
    searchRemote: (search: RemoteSearch) => {
      asked.push(search);
      return answers[asked.length - 1]?.() ?? Promise.reject(new Error("no more answers"));
    },
  } as unknown as Backend);
  store.words = "soporte";
  await store.search();
  // New words in the field do not change what the shown answer is about.
  store.words = "ventas";
  await store.more();
  expect(store.now).toEqual({ is: "refused", problem: { why: "busy" } });
  await store.more();
  expect(asked.map(({ words, page }) => [words, page])).toEqual([
    ["soporte", 1],
    ["soporte", 2],
    ["soporte", 2],
  ]);
  expect(store.jobs.map(({ title }) => title)).toEqual(["a", "b", "c"]);
  expect(store.now).toEqual({ is: "answered", isLast: true });
});

test("a new search takes the place of a part that is still on its way", async () => {
  const open: PromiseWithResolvers<RemoteView>[] = [];
  const store = new RemoteStore(() => "MX");
  store.start({
    searchRemote: () => {
      const request = Promise.withResolvers<RemoteView>();
      open.push(request);
      return request.promise;
    },
  } as unknown as Backend);
  store.words = "soporte";
  const first = store.search();
  open[0]?.resolve({ jobs: [job("a")], is_last: false });
  await first;
  const more = store.more();
  store.words = "ventas";
  const next = store.search();
  // The same search again asks nothing.
  await store.search();
  open[1]?.resolve({ jobs: [job("b")], is_last: false });
  await more;
  expect(store.now).toEqual({ is: "asking" });
  open[2]?.resolve({ jobs: [job("c")], is_last: true });
  await next;
  expect(open.length).toBe(3);
  expect(store.jobs.map(({ title }) => title)).toEqual(["c"]);
});

test("the case of a board in a link does not matter", async () => {
  const checked: string[] = [];
  const store = start({
    follow: () => Promise.resolve({ can_undo: true, can_redo: false }),
    find: () => Promise.resolve(view({ companies: [company] })),
    checkCompany: (board) => {
      checked.push(board);
      return Promise.resolve();
    },
  });
  expect(await store.follow("lever/Casa-Nube")).toBe(true);
  expect(store.isFollowed("lever/Casa-Nube")).toBe(true);
  expect(checked).toEqual([BOARD]);
});

test("two rows with the same page are saved apart, and an unexpected error does not leave one waiting", async () => {
  const saving = new SavingStore(new JobStore());
  const quiet = vi.spyOn(console, "error").mockImplementation(() => undefined);
  await saving.save(`${BOARD} 1`, () => Promise.reject(new Error("a strange answer")));
  expect(saving.of(`${BOARD} 1`)).toEqual({ is: "refused", problem: { why: "not_saved" } });
  expect(saving.of(`${BOARD} 2`)).toBeUndefined();
  expect(quiet).toHaveBeenCalledOnce();
  quiet.mockRestore();
});
