import { readFileSync } from "node:fs";
import type { FillResult, Request } from "../../src/messages.ts";
import type { Desk, OpenPopup } from "./desk.ts";
import { expect, test } from "./fixtures.ts";

const FORMS = new URL("../../../../fixtures/forms/", import.meta.url);
const JOB = readFileSync(new URL("../../../../fixtures/jobs/ben-carter-1.txt", import.meta.url), "utf8");
const SITE = "https://jobs.example/hotel-mirador/";

type OfTab<R> = R extends { readonly tab: number } ? Omit<R, "tab"> : never;

/** Asks the worker for something about the page under the popup, as the popup does. */
async function askWorker(popup: OpenPopup, request: OfTab<Request>): Promise<unknown> {
  return popup.run(`(async () => {
    const [{ id }] = await chrome.tabs.query({ active: true, currentWindow: true });
    return chrome.runtime.sendMessage({ ...${JSON.stringify(request)}, tab: id });
  })()`);
}

async function result(popup: OpenPopup, request: OfTab<Request>): Promise<FillResult> {
  const outcome = (await askWorker(popup, request)) as { is: string; value: FillResult };
  expect(outcome).toMatchObject({ is: "done" });
  return outcome.value;
}

/** An application with its files. */
async function preparedJob(desk: Desk): Promise<{ id: string; title: string; company: string }> {
  await desk.ask("add_job", { text: JOB });
  const { jobs } = (await desk.ask("jobs")) as { jobs: { id: string }[] };
  const id = jobs[0]?.id ?? "";
  await desk.ask("happen", { ids: [id], happened: { event: "prepare" } });
  await expect
    .poll(() => desk.ask("files", { id }), { timeout: 20_000 })
    .toMatchObject({ files: expect.anything() });
  return { id, title: "Backend developer", company: "" };
}

for (const name of ["ashby.html", "workable.html"]) {
  test(`the form of ${name} is filled with the application, from the app to the page`, async ({ desk }) => {
    const address = `${SITE}${name}`;
    const page = await desk.visit(`${address}?source=friend`, {
      [`${address}?source=friend`]: readFileSync(new URL(name, FORMS), "utf8"),
      [`${SITE}controlled.js`]: readFileSync(new URL("controlled.js", FORMS), "utf8"),
    });
    const job = await preparedJob(desk);
    const popup = await desk.press(page);
    const filled = await result(popup, { ask: "fill", job });
    if (filled.is !== "filled") throw new Error(`the form is ${filled.is}`);
    const ready = filled.fields.filter(({ is }) => is === "ready");
    expect(ready.length).toBeGreaterThanOrEqual(3);
    expect(ready.map(({ label, state }) => [label, state])).toEqual(
      ready.map(({ label }) => [label, "filled"]),
    );
    await expect(page.getByLabel(/email/iu)).toHaveValue("ben.carter@example.com");
    await expect(page.getByText(/^Ben Carter CV\.pdf/u)).toBeVisible();

    expect(await result(popup, { ask: "filled" })).toEqual(filled);
    const undone = await result(popup, { ask: "undo" });
    expect(undone).toMatchObject({ is: "undone" });
    await expect(page.getByLabel(/email/iu)).toHaveValue("");
    expect(await page.evaluate(() => (globalThis as unknown as { submits: number }).submits)).toBe(0);
  });
}
