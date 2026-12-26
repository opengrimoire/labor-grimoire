import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import type { Desk, OpenPopup, Pages } from "./desk.ts";

const FORMS = new URL("../../../../fixtures/forms/", import.meta.url);
const JOB = readFileSync(new URL("../../../../fixtures/jobs/ben-carter-1.txt", import.meta.url), "utf8");
const SITE = "https://jobs.example/hotel-mirador/";

/** A handmade form with its script, at an address of its own. */
export function formPage(name: string): { readonly address: string; readonly pages: Pages } {
  const address = `${SITE}${name}?source=friend`;
  return {
    address,
    pages: {
      [address]: readFileSync(new URL(name, FORMS), "utf8"),
      [`${SITE}controlled.js`]: readFileSync(new URL("controlled.js", FORMS), "utf8"),
    },
  };
}

export interface PreparedJob {
  readonly id: string;
  readonly title: string;
  readonly company: string;
}

/** Asks for the application to a job, and waits until it has its files. */
export async function prepare(desk: Desk, id: string): Promise<void> {
  await desk.ask("happen", { ids: [id], happened: { event: "prepare" } });
  await expect
    .poll(() => desk.ask("files", { id }), { timeout: 20_000 })
    .toMatchObject({ files: expect.anything() });
}

/** An application with its files. */
export async function preparedJob(desk: Desk): Promise<PreparedJob> {
  await desk.ask("add_job", { text: JOB });
  const { jobs } = (await desk.ask("jobs")) as {
    jobs: { id: string; about: { title: string; company: string } }[];
  };
  const [job] = jobs;
  if (!job) throw new Error("the app did not keep the job");
  await prepare(desk, job.id);
  return { id: job.id, title: job.about.title, company: job.about.company };
}

/** Goes from the press on the button of the extension to the fill, for the job with this title. */
export async function fillFromPopup(desk: Desk, page: Page, title: string): Promise<OpenPopup> {
  const popup = await desk.press(page);
  await popup.shows("Fill in th");
  if (!(await popup.text()).includes("Application for this form"))
    await popup.press("Fill in the form on this page");
  await popup.choose(title);
  expect(await popup.shows("Undo cannot reverse that.")).toContain(title);
  await popup.press("Fill in this form");
  return popup;
}
