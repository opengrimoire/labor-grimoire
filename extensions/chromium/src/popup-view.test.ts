import { afterEach, beforeEach, expect, test, vi } from "vitest";
import shared from "../../../fixtures/boundary/extensions.json" with { type: "json" };
import type { FilledField, FilledForm, Request } from "./messages";
import { LONGEST_POSTING, Popup, type Browser } from "./popup-view.svelte";

const ADDRESS = "https://jobs.bakery.example/jobs/12";
const PAGE = {
  text: "Bakes bread for the neighborhood.",
  title: "Head baker",
  company: "",
  place: "",
  salary: "",
  contract: "",
  posted: "",
};
const HELLO = { is: "done", value: { app: "0.1.0" } };
const TAB = 7;

function done(value: unknown): unknown {
  return { is: "done", value };
}

interface Asked {
  readonly browser: Browser;
  readonly requests: Request[];
  readonly readJob: ReturnType<typeof vi.fn>;
  readonly allow: ReturnType<typeof vi.fn>;
  readonly holdMarks: ReturnType<typeof vi.fn>;
}

/** A browser on the page of a job, with an app that answers. */
function browserWith(changes: {
  readonly address?: string | undefined;
  readonly page?: unknown;
  readonly hello?: unknown;
  readonly save?: unknown;
  /** The answers to the other requests. */
  readonly answers?: Partial<Record<Request["ask"], unknown>>;
  readonly isOld?: boolean;
  readonly isAllowed?: boolean;
}): Asked {
  const requests: Request[] = [];
  const { page = PAGE, hello = HELLO, save, isOld = false, isAllowed = true, answers = {} } = changes;
  const address = "address" in changes ? changes.address : ADDRESS;
  const all = { hello, save_job: save, jobs: done([]), filled: done(null), ...answers };
  const readJob = vi.fn(() => (page instanceof Error ? Promise.reject(page) : Promise.resolve(page)));
  const allow = vi.fn(() => Promise.resolve(isAllowed));
  const holdMarks = vi.fn();
  const browser: Browser = {
    tab: () => Promise.resolve(TAB),
    address: () => Promise.resolve(address),
    readJob,
    allow,
    holdMarks,
    send: (request) => {
      requests.push(request);
      return Promise.resolve(all[request.ask]);
    },
    isOld: () => Promise.resolve(isOld),
  };
  return { browser, requests, readJob, allow, holdMarks };
}

async function open(asked: Asked): Promise<Popup> {
  const popup = new Popup(asked.browser);
  await popup.open();
  return popup;
}

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  vi.spyOn(console, "info").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

test("the person saves what they see, with their changes", async () => {
  const asked = browserWith({ save: { is: "done", value: shared.saved } });
  const popup = await open(asked);
  expect(popup.view).toMatchObject({ is: "found", willWait: false, job: { ...PAGE, address: ADDRESS } });
  await popup.save(" Head baker, nights ", "Roble Bakery");
  expect(asked.requests.at(-1)).toEqual({
    ask: "save_job",
    ...PAGE,
    address: ADDRESS,
    title: "Head baker, nights",
    company: "Roble Bakery",
  });
  expect(popup.view).toEqual({ is: "saved", job: shared.saved.job, isNew: true });
  expect(asked.readJob).toHaveBeenCalledOnce();
});

test("a job can wait for a closed app", async () => {
  const popup = await open(browserWith({ hello: { is: "failed", why: "closed" }, save: { is: "waits" } }));
  expect(popup.view).toMatchObject({ is: "found", willWait: true });
  await popup.save("Head baker", "");
  expect(popup.view).toEqual({ is: "waits" });
});

test("a job that the app does not take stays in the popup, and says why", async () => {
  const saves = [
    [{ is: "failed", why: "full" }, "full"],
    [{ is: "done", value: "<b>saved</b>" }, "unreadable"],
    [undefined, "unconnected"],
  ];
  for (const [save, failure] of saves) {
    const popup = await open(browserWith({ save }));
    await popup.save("Night baker", "");
    expect(popup.view).toMatchObject({
      is: "found",
      failure,
      isSaving: false,
      job: { title: "Night baker" },
    });
  }
});

test("two presses save one job", async () => {
  const asked = browserWith({ save: { is: "done", value: shared.saved } });
  const popup = await open(asked);
  await Promise.all([popup.save("Head baker", ""), popup.save("Head baker", "")]);
  await popup.save("Head baker", "");
  expect(asked.requests.map(({ ask }) => ask)).toEqual(["hello", "filled", "jobs", "save_job"]);
});

test("nothing is read on a site that forbids programs", async () => {
  const asked = browserWith({ address: "https://mx.indeed.com/viewjob?jk=1" });
  expect((await open(asked)).view).toEqual({ is: "closed_site", site: "Indeed" });
  expect(asked.readJob).not.toHaveBeenCalled();
});

test("nothing is read when the app cannot take it or the extension is old", async () => {
  for (const why of ["old_app", "old_extension", "not_kept", "unconnected"]) {
    const asked = browserWith({ hello: { is: "failed", why } });
    expect((await open(asked)).view).toEqual({ is: "failed", why });
    expect(asked.readJob).not.toHaveBeenCalled();
  }
  const asked = browserWith({ isOld: true });
  expect((await open(asked)).view).toEqual({ is: "old" });
  expect(asked.readJob).not.toHaveBeenCalled();
});

test("a page without a job says so", async () => {
  for (const changes of [
    { address: undefined },
    { address: "chrome://extensions/" },
    { address: "file:///home/ana/job.html" },
    { page: new Error("the browser does not allow this page") },
    { page: null },
    { page: { ...PAGE, text: " \n" } },
    { page: { ...PAGE, title: { toString: "Head baker" } } },
    { page: { ...PAGE, more: "1" } },
  ]) {
    expect((await open(browserWith(changes))).view).toEqual({ is: "unread" });
  }
});

test("a posting is measured as the app does, and is never cut", async () => {
  const longest = "ñ".repeat(LONGEST_POSTING / 2);
  expect((await open(browserWith({ page: { ...PAGE, text: longest } }))).view).toMatchObject({ is: "found" });
  expect((await open(browserWith({ page: { ...PAGE, text: `${longest}n` } }))).view).toEqual({
    is: "failed",
    why: "too_large",
  });
});

const HERE = { ...shared.saved.job, is_here: true };
const OTHER = { id: "018f3a1c-0000-7000-8000-000000000002", title: "Cashier", company: "", is_here: false };

function filledWith(...fields: readonly Partial<FilledField>[]): FilledForm {
  return {
    is: "filled",
    form: 1,
    page: ADDRESS,
    job: { id: HERE.id, title: HERE.title, company: HERE.company },
    docx: [],
    fields: fields.map((field, position) => ({
      key: String(position),
      label: "Email",
      is: "ready",
      group: "",
      written: { as: "text", text: "ana@example.com" },
      text: "ana@example.com",
      reuse: "no",
      state: "filled",
      ...field,
    })),
  };
}

test("a page of a job that the app has offers to fill its form", async () => {
  const form = filledWith({});
  const asked = browserWith({ answers: { jobs: done([HERE, OTHER]), fill: done(form) } });
  const popup = await open(asked);
  expect(popup.view).toMatchObject({ is: "choose", chosen: HERE, page: "known" });
  expect(asked.readJob).not.toHaveBeenCalled();
  await Promise.all([popup.fill(), popup.fill()]);
  expect(asked.requests.filter(({ ask }) => ask === "fill")).toEqual([
    { ask: "fill", tab: TAB, job: form.job },
  ]);
  expect(popup.view).toMatchObject({ is: "filled", form });
});

test("a page that the app takes for a saved job can still be another one", async () => {
  const popup = await open(browserWith({ answers: { jobs: done([HERE, OTHER]) } }));
  await popup.toAnotherJob();
  expect(popup.view).toMatchObject({ is: "found", jobs: [HERE, OTHER], willWait: false, job: PAGE });

  // Without a text to save, the person can still fill the form.
  for (const [text, page] of [
    ["", "unread"],
    ["n".repeat(LONGEST_POSTING + 1), "too_large"],
  ] as const) {
    const asked = browserWith({ page: { ...PAGE, text }, answers: { jobs: done([HERE]) } });
    const empty = await open(asked);
    await empty.toAnotherJob();
    expect(empty.view).toMatchObject({ is: "choose", chosen: HERE, page });
    await empty.toAnotherJob();
    expect(asked.readJob).toHaveBeenCalledTimes(1);
  }
});

test("nobody guesses the application when the page does not tell it", async () => {
  const twice = [HERE, { ...OTHER, is_here: true }];
  for (const jobs of [[OTHER], twice]) {
    const asked = browserWith({ answers: { jobs: done(jobs) } });
    const popup = await open(asked);
    expect(popup.view).toMatchObject({ is: "found", jobs });
    await popup.toForm();
    expect(popup.view).toMatchObject({ is: "choose", chosen: undefined });
    await popup.fill();
    expect(asked.requests.some(({ ask }) => ask === "fill")).toBe(false);
  }
});

test("a page with only a form can be filled", async () => {
  const popup = await open(browserWith({ page: { ...PAGE, text: "" }, answers: { jobs: done([OTHER]) } }));
  expect(popup.view).toMatchObject({ is: "choose", chosen: undefined, page: "unread" });
  popup.choose(OTHER);
  expect(popup.view).toMatchObject({ chosen: OTHER });
});

test("a form that cannot be filled says why, and the person can try again", async () => {
  const cases = [
    [done({ is: "no_form" }), "no_form"],
    [done({ is: "too_big" }), "too_big"],
    [done({ is: "unread" }), "unread"],
    [{ is: "failed", why: "no_job" }, "no_job"],
    [{ is: "waits" }, "closed"],
    [undefined, "unconnected"],
  ];
  for (const [fill, problem] of cases) {
    const popup = await open(browserWith({ answers: { jobs: done([HERE]), fill } }));
    await popup.fill();
    expect(popup.view).toMatchObject({ is: "choose", isFilling: false, problem });
  }
});

test("a new popup shows what the last one filled, but not when the page went on", async () => {
  const form = filledWith({}, { is: "yours", written: null, state: null });
  const asked = browserWith({ answers: { filled: done(form) } });
  expect((await open(asked)).view).toMatchObject({ is: "filled", form });
  expect(asked.holdMarks).toHaveBeenCalledWith(TAB);
  expect(asked.readJob).not.toHaveBeenCalled();

  const gone = browserWith({ answers: { filled: done(filledWith({ state: "gone" })) } });
  expect((await open(gone)).view).toMatchObject({ is: "found" });
});

test("two proposals can be on their way, and nothing starts after an undo", async () => {
  const look = { is: "look", state: "empty" } as const;
  const waiting: ((outcome: unknown) => void)[] = [];
  const slow = {
    then: (resolve: (outcome: unknown) => void): void => {
      waiting.push(resolve);
    },
  };
  const asked = browserWith({
    answers: { filled: done(filledWith(look, look)), use: slow, undo: slow },
  });
  const popup = await open(asked);
  const first = popup.use(0);
  const second = popup.use(1);
  await popup.use(1);
  expect(popup.view).toMatchObject({ running: [0, 1] });
  await vi.waitFor(() => {
    expect(waiting).toHaveLength(2);
  });
  waiting[0]?.(done(filledWith({}, look)));
  await first;
  expect(popup.view).toMatchObject({ running: [1], form: filledWith({}, look) });
  waiting[1]?.({ is: "failed", why: "closed" });
  await second;
  expect(popup.view).toMatchObject({ is: "filled", running: [], problem: "closed" });

  const undo = popup.undo();
  await popup.use(1);
  await vi.waitFor(() => {
    expect(waiting).toHaveLength(3);
  });
  waiting[2]?.(done({ is: "undone", job: HERE.id, left: [{ position: 0, label: "Email" }] }));
  await undo;
  expect(popup.view).toEqual({ is: "undone", job: HERE.id, left: [{ position: 0, label: "Email" }] });
  expect(asked.requests.filter(({ ask }) => ask === "use")).toHaveLength(2);
});

test("the browser asks for the site of a form, and only then the form is filled", async () => {
  const site = "https://jobs.lever.co";
  const form = filledWith({});
  const answers = { jobs: done([HERE]), fill: done({ is: "elsewhere", site }), fill_allowed: done(form) };
  const allowing = browserWith({ answers });
  const popup = await open(allowing);
  await popup.fill();
  expect(popup.view).toMatchObject({ is: "choose", isFilling: false, site, problem: undefined });
  expect(allowing.allow).not.toHaveBeenCalled();

  const filled = popup.fill();
  // The browser refuses a question that does not come right after the press, and the worker knows it before.
  expect(allowing.allow).toHaveBeenCalledWith(site);
  expect(allowing.requests.at(-1)).toMatchObject({ ask: "fill_allowed", tab: TAB, site });
  await filled;
  expect(popup.view).toMatchObject({ is: "filled", form });

  const refusing = await open(browserWith({ answers, isAllowed: false }));
  await refusing.fill();
  await refusing.fill();
  expect(refusing.view).toMatchObject({ is: "choose", isFilling: false, site, problem: "not_allowed" });
});
