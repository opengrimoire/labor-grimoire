import { afterEach, beforeEach, expect, test, vi } from "vitest";
import shared from "../../../fixtures/boundary/extensions.json" with { type: "json" };
import type { Request } from "./messages";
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

interface Asked {
  readonly browser: Browser;
  readonly requests: Request[];
  readonly readJob: ReturnType<typeof vi.fn>;
}

/** A browser on the page of a job, with an app that answers. */
function browserWith(changes: {
  readonly address?: string | undefined;
  readonly page?: unknown;
  readonly hello?: unknown;
  readonly save?: unknown;
  readonly isOld?: boolean;
}): Asked {
  const requests: Request[] = [];
  const { page = PAGE, hello = HELLO, save, isOld = false } = changes;
  const address = "address" in changes ? changes.address : ADDRESS;
  const readJob = vi.fn(() => (page instanceof Error ? Promise.reject(page) : Promise.resolve(page)));
  const browser: Browser = {
    address: () => Promise.resolve(address),
    readJob,
    send: (request) => {
      requests.push(request);
      return Promise.resolve(request.ask === "hello" ? hello : save);
    },
    isOld: () => Promise.resolve(isOld),
  };
  return { browser, requests, readJob };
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
  expect(asked.requests[1]).toEqual({
    ask: "save_job",
    ...PAGE,
    address: ADDRESS,
    title: "Head baker, nights",
    company: "Roble Bakery",
  });
  expect(popup.view).toEqual({ is: "saved", title: "Head baker", isNew: true });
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
  expect(asked.requests.map(({ ask }) => ask)).toEqual(["hello", "save_job"]);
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
