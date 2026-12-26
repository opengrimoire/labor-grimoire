import type { Desk } from "./desk.ts";
import { expect, test } from "./fixtures.ts";
import { fillFromPopup, formPage, prepare } from "./jobs.ts";

/** One invented job for each system of forms. */
const JOBS = [
  { form: "ashby.html", title: "Night auditor", company: "Hotel Mirador" },
  { form: "greenhouse.html", title: "Assistant hotel manager", company: "Casa Roble Hotels" },
  { form: "lever.html", title: "Front desk supervisor", company: "Bodega Norte Suites" },
  { form: "workable.html", title: "Guest service lead", company: "Pine Street Inn" },
] as const;
type Job = (typeof JOBS)[number];

const TEXT = [
  "<p>We are a small company with 40 people, and we answer every application in two weeks.</p>",
  "<h2>Requirements</h2><ul><li>Two years of experience with guests</li><li>Night shifts and weekends</li>",
  "<li>Reservations and payments at the front desk</li></ul>",
  "<p>You work with a team of five. The shift has a meal, and the bus home is paid by the company.</p>",
].join("");

const postingOf = ({ form }: Job): string => `https://work.example/${form}`;

function posting({ title, company }: Job): string {
  const data = {
    "@context": "https://schema.org",
    "@type": "JobPosting",
    title,
    hiringOrganization: { "@type": "Organization", name: company },
    jobLocation: { address: { addressLocality: "Austin", addressCountry: "US" } },
    description: TEXT,
  };
  return `<!doctype html><html lang="en"><title>${title}</title>
    <script type="application/ld+json">${JSON.stringify(data)}</script><main><h1>${title}</h1>${TEXT}</main></html>`;
}

interface Row {
  readonly id: string;
  readonly state: string;
  readonly about: { readonly title: string; readonly company: string; readonly address: string };
}

async function rows(desk: Desk): Promise<readonly Row[]> {
  return ((await desk.ask("jobs")) as { jobs: readonly Row[] }).jobs;
}

/** The job as the app has it. */
async function saved(desk: Desk, job: Job): Promise<Row> {
  const row = (await rows(desk)).find(({ about }) => about.address === postingOf(job));
  if (!row) throw new Error(`the app has no job "${job.title}"`);
  return row;
}

// Each check goes on from where the one before it ended.
test.describe.configure({ mode: "serial" });

test("each job is saved from its page", async ({ desk }) => {
  for (const job of JOBS) {
    const address = postingOf(job);
    const page = await desk.visit(address, { [address]: posting(job) });
    const popup = await desk.press(page);
    await popup.press("Save this job");
    await popup.shows("Saved in Labor Grimoire.");
    await popup.close();
    await page.close();
    expect((await saved(desk, job)).about).toMatchObject({ title: job.title, company: job.company });
  }
});

test("each job gets its application", async ({ desk }) => {
  for (const job of JOBS) await prepare(desk, (await saved(desk, job)).id);
});

for (const job of JOBS) {
  test(`the form of ${job.form} is filled, with 0 submits and 0 requests that leave`, async ({ desk }, {
    annotations,
  }) => {
    const { address, pages } = formPage(job.form);
    const page = await desk.visit(address, pages);
    const popup = await fillFromPopup(desk, page, job.title);
    const shown = await popup.shows("Filled in:");
    annotations.push({ type: "result", description: /Filled in: \d+/u.exec(shown)?.[0].toLowerCase() ?? "" });
    await expect(page.getByLabel(/email/iu)).toHaveValue("ben.carter@example.com");
    await expect(page.getByText(/^Ben Carter CV\.pdf/u)).toBeVisible();
    expect((await saved(desk, job)).state).not.toBe("sent");
    await popup.close();
    await page.close();
  });
}

test("the person sends them, and each one has its state", async ({ desk }) => {
  const ids: string[] = [];
  for (const job of JOBS) ids.push((await saved(desk, job)).id);
  await desk.ask("happen", { ids, happened: { event: "send", on: null } });
  await desk.ask("happen", { ids: ids.slice(0, 1), happened: { event: "talk" } });
  const states: string[] = [];
  for (const job of JOBS) states.push((await saved(desk, job)).state);
  expect(states).toEqual(["talking", "sent", "sent", "sent"]);
});
