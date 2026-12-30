import { expect, test, vi } from "vitest";
import JOB from "../../../../../fixtures/boundary/job-view.json";
import PROFILE from "../../../../../fixtures/boundary/profile-view.json";
import {
  CoreError,
  type Backend,
  type JobRow,
  type JobView,
  type Problem,
  type Progress,
} from "$lib/backend";
import { jobView } from "$lib/backend/job";
import { profileView } from "$lib/backend/profile";
import { JobStore } from "./store.svelte";

const profile = profileView(PROFILE, "profile");
const sample = jobView(JOB, "job");
const possible = { can_undo: true, can_redo: false };

function job(id: string, title = id): JobView {
  return { ...sample, id, about: { ...sample.about, title } };
}

function row({ id, added, opening, about, state, can, failed, sent, next, closed }: JobView): JobRow {
  return { id, added, opening, about, state, can, failed, sent, next, closed };
}

/** A core that keeps jobs in memory. A test can replace one of its answers. */
function start(...saved: JobView[]): {
  store: JobStore;
  core: Record<"job" | "addJob" | "undo", unknown>;
  saved: JobView[];
} {
  const find = (id: string): JobView => {
    const found = saved.find((one) => one.id === id);
    if (!found) throw new CoreError({ kind: "no_job" });
    return found;
  };
  const list = () => ({ jobs: saved.map(row), ...possible });
  const core = {
    jobs: () => Promise.resolve(list()),
    job: (id: string) => Promise.resolve().then(() => find(id)),
    addJob: (text: string) => {
      const known = saved.find(({ about }) => about.title === text);
      const view = known ?? job(`j${String(saved.length + 1)}`, text);
      if (!known) saved.unshift(view);
      return Promise.resolve({ view, is_new: !known });
    },
    changeJob: (id: string) => {
      const view = job(id, "Changed");
      saved.splice(saved.indexOf(find(id)), 1, view);
      return Promise.resolve(view);
    },
    removeJob: (id: string) => {
      saved.splice(saved.indexOf(find(id)), 1);
      return Promise.resolve(list());
    },
    undo: () =>
      Promise.resolve({
        view: profile,
        job: null as string | null,
        applications: [] as string[],
        library: false,
        companies: false,
      }),
  };
  const store = new JobStore();
  store.start(core as unknown as Backend);
  store.steps.start(core as unknown as Backend, possible);
  return { store, core, saved };
}

const titles = (store: JobStore): string[] | undefined => store.rows?.map(({ about }) => about.title);
const fails = (problem: Problem) => () => Promise.reject(new CoreError(problem));

test("a new job is first in the list, and a text that is there already opens its job", async () => {
  const { store } = start(job("j1", "Cashier"));
  await store.load();
  expect(await store.add("Baker")).toBe("new");
  expect(titles(store)).toEqual(["Baker", "Cashier"]);
  expect(store.opened).toBeUndefined();
  expect(await store.add("Cashier")).toBe("known");
  expect(titles(store)).toEqual(["Baker", "Cashier"]);
  expect(store.job?.id).toBe("j1");
});

test("a text that is not a job is a problem of the field, and not a lost change", async () => {
  const { store, core } = start();
  await store.load();
  core.addJob = fails({ kind: "posting", detail: "too_long" });
  expect(await store.add("long")).toBe("too_long");
  expect(store.steps.hasFailed).toBe(false);
  core.addJob = fails({ kind: "too_many" });
  expect(await store.add("one more")).toBe("not_saved");
  expect(store.steps.hasFailed).toBe(true);
});

test("the page shows the job that the person opened last", async () => {
  const { store } = start(job("j1"), job("j2"));
  await store.load();
  await Promise.all([store.open("j1"), store.open("j2")]);
  expect(store.job?.id).toBe("j2");
  const late = store.open("j1");
  store.close();
  await late;
  expect(store.opened).toBeUndefined();
  expect(store.isUnread).toBe(false);
});

test("a job that cannot be read is a failure that can be tried again", async () => {
  const { store, core } = start(job("j1"));
  await store.load();
  const read = core.job;
  core.job = fails({ kind: "no_job" });
  await store.open("j1");
  expect(store.isUnread).toBe(true);
  core.job = read;
  await store.load();
  expect(store.isUnread).toBe(false);
  expect(store.job?.id).toBe("j1");
});

test("a correction changes the job and its row", async () => {
  const { store } = start(job("j1", "Cashier"));
  await store.load();
  await store.open("j1");
  await store.change("j1", [{ change: "write", field: "title", text: "Changed" }]);
  expect(store.job?.about.title).toBe("Changed");
  expect(titles(store)).toEqual(["Changed"]);
});

test("undo of a removal shows the list with the job, and undo of a correction opens the job", async () => {
  const { store, core, saved } = start(job("j1", "Cashier"), job("j2", "Baker"));
  await store.load();
  await store.open("j1");
  await store.remove("j1");
  expect(store.opened).toBeUndefined();
  expect(titles(store)).toEqual(["Baker"]);
  core.undo = () => {
    saved.unshift(job("j1", "Cashier"));
    return Promise.resolve({ view: profile, job: "j1", applications: [], library: false, companies: false });
  };
  await store.steps.undo();
  expect(titles(store)).toEqual(["Cashier", "Baker"]);
  expect(store.opened).toBeUndefined();
  core.undo = () =>
    Promise.resolve({ view: profile, job: "j2", applications: [], library: false, companies: false });
  await store.steps.undo();
  await vi.waitFor(() => {
    expect(store.job?.id).toBe("j2");
  });
});

test("undo of a step of several applications opens no page, and shows the open job as it is now", async () => {
  const { store, core, saved } = start(job("j1", "Cashier"), job("j2", "Baker"));
  await store.load();
  core.undo = () => {
    saved.splice(
      0,
      2,
      { ...job("j1", "Cashier"), state: "ready" },
      { ...job("j2", "Baker"), state: "ready" },
    );
    return Promise.resolve({
      view: profile,
      job: null,
      applications: ["j1", "j2"],
      library: false,
      companies: false,
    });
  };
  await store.steps.undo();
  expect(store.rows?.map(({ state }) => state)).toEqual(["ready", "ready"]);
  expect(store.opened).toBeUndefined();

  await store.open("j2");
  saved.splice(1, 1, { ...job("j2", "Baker"), state: "sent" });
  await store.steps.undo();
  expect(store.opened).toBe("j2");
  expect(store.job?.state).toBe("ready");
});

test("the state of an application reaches the open job, and the same state is no change", async () => {
  const { store } = start(job("j1"));
  await store.open("j1");
  const before = store.job;
  store.update(row(job("j1")));
  expect(store.job).toBe(before);
  store.update({ ...row(job("j1")), state: "preparing" });
  expect(store.job?.state).toBe("preparing");
  expect(store.job?.requirements).toEqual(sample.requirements);
});

test("a text that is no address is a problem of the field, and not a lost change", async () => {
  const { store, core } = start(job("j1"));
  await store.open("j1");
  expect(await store.writeAddress("j1", "casanube.example.mx")).toBe("saved");
  Object.assign(core, { changeJob: fails({ kind: "refused", detail: "unfit" }) });
  expect(await store.writeAddress("j1", "call us")).toBe("refused");
  expect(store.steps.hasFailed).toBe(false);
  Object.assign(core, { changeJob: fails({ kind: "too_many" }) });
  expect(await store.writeAddress("j1", "casanube.example.mx")).toBe("not_saved");
  expect(store.steps.hasFailed).toBe(true);
});

test("the work in the background is asked again after an error, from where it was", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const { store, core } = start(job("j1"));
  await store.load();
  const progress = vi
    .fn<Backend["progress"]>()
    .mockResolvedValueOnce({
      number: 1,
      jobs: [{ ...row(job("j1")), state: "ready" }],
      from_browser: false,
      companies: false,
    })
    .mockRejectedValueOnce(new Error("lost"))
    .mockReturnValue(new Promise(() => undefined));
  Object.assign(core, { progress });
  void store.watch(0);
  await vi.waitFor(() => {
    expect(progress.mock.calls).toEqual([[0], [1], [1]]);
  });
  expect(store.rows?.[0]?.state).toBe("ready");
});

test("a list that came while an application was finished is read again", async () => {
  const { store, core, saved } = start({ ...job("j1"), state: "preparing" });
  let report: (progress: Progress) => void = () => undefined;
  const progress = vi
    .fn<Backend["progress"]>()
    .mockReturnValueOnce(new Promise((resolve) => (report = resolve)))
    .mockReturnValue(new Promise(() => undefined));
  const old = { jobs: saved.map(row), ...possible };
  const ready = { ...job("j1"), state: "ready" } as const;
  const list = vi.fn<Backend["jobs"]>().mockImplementationOnce(async () => {
    report({ number: 1, jobs: [row(ready)], from_browser: false, companies: false });
    await vi.waitFor(() => {
      expect(progress).toHaveBeenCalledTimes(2);
    });
    return old;
  });
  list.mockResolvedValue({ jobs: [row(ready)], ...possible });
  Object.assign(core, { progress, jobs: list });
  void store.watch(0);
  await store.load();
  expect(list).toHaveBeenCalledTimes(2);
  expect(store.rows?.map(({ state }) => state)).toEqual(["ready"]);
});

test("a job that the browser saved comes into the list, and undo knows it", async () => {
  const { store, core } = start(job("j1"));
  await store.load();
  const progress = vi
    .fn<Backend["progress"]>()
    .mockResolvedValueOnce({ number: 1, jobs: [row(job("j2"))], from_browser: true, companies: false })
    .mockReturnValue(new Promise(() => undefined));
  const jobs = () =>
    Promise.resolve({ jobs: [row(job("j2")), row(job("j1"))], can_undo: true, can_redo: false });
  Object.assign(core, { progress, jobs });
  void store.watch(0);
  await vi.waitFor(() => {
    expect(store.rows?.map(({ id }) => id)).toEqual(["j2", "j1"]);
  });
  expect(store.steps.canUndo).toBe(true);
  expect(store.visits).toBe(1);
});

test("a review goes through its applications in order, and stops at the ends", async () => {
  const { store } = start(job("j1"), job("j2"), job("j3"), job("j4"));
  await store.load();
  await store.open("j3", { among: ["j3", "j1", "j2"] });
  expect(store.neighbor(-1)).toBeUndefined();
  await store.go(-1);
  expect(store.job?.id).toBe("j3");
  await store.go(1);
  await store.go(1);
  expect(store.job?.id).toBe("j2");
  expect(store.neighbor(1)).toBeUndefined();
  expect(store.neighbor(-1)).toBe("j1");
});

test("a review ends with another job, or with the list", async () => {
  const { store } = start(job("j1"), job("j2"), job("j3"));
  await store.load();
  await store.open("j1", { among: ["j1", "j2"] });
  await store.open("j3", { paper: "form" });
  expect(store.among).toEqual([]);
  expect(store.paper).toBe("form");
  await store.open("j1", { among: ["j1", "j2"], paper: "letter" });
  store.close();
  expect(store.among).toEqual([]);
  expect(store.paper).toBeUndefined();
});
