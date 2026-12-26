import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import type { Desk, Pages } from "./desk.ts";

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

/** An application with its files. */
export async function preparedJob(desk: Desk): Promise<PreparedJob> {
  await desk.ask("add_job", { text: JOB });
  const { jobs } = (await desk.ask("jobs")) as {
    jobs: { id: string; about: { title: string; company: string } }[];
  };
  const [job] = jobs;
  if (!job) throw new Error("the app did not keep the job");
  await desk.ask("happen", { ids: [job.id], happened: { event: "prepare" } });
  await expect
    .poll(() => desk.ask("files", { id: job.id }), { timeout: 20_000 })
    .toMatchObject({ files: expect.anything() });
  return { id: job.id, title: job.about.title, company: job.about.company };
}
