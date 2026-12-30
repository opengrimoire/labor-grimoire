import { expect, type Page } from "@playwright/test";

/** An invented form, as the extension will send it. */
export const QUESTIONS = [
  { section: "About you", label: "First name", input: "text" },
  { section: "About you", label: "Email", input: "text" },
  { section: "About you", label: "Resume", input: "file" },
  { section: "About you", label: "Cover letter", input: "file", is_required: false },
  { section: "The job", label: "What is your expected annual salary?", input: "text" },
  { section: "The job", label: "Are you willing to travel?", input: "choice", options: ["Yes", "No"] },
  {
    section: "The job",
    label: "Why do you want to work here?",
    description: "Two or three sentences are enough.",
    input: "long_text",
    is_required: false,
  },
  { section: "The job", label: "How many piglets fit in a teapot?", input: "text" },
  { section: "Voluntary", label: "Gender", input: "choice", options: ["Woman", "Man", "Other"] },
];

/** Asks the core of a page for something that the page itself has no button for. */
export async function askCore(page: Page, id: string, command: string, input: unknown): Promise<unknown> {
  const person = new URL(page.url()).searchParams.get("person");
  const answer = await page.request.post("/core", {
    data: { page: { id, person, not_kept: null }, command, input },
  });
  if (!answer.ok()) throw new Error(await answer.text());
  return answer.json();
}

/** Gives the invented form to the newest job of a page, in the place of the extension. */
export async function receiveForm(page: Page, id: string): Promise<void> {
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  await askCore(page, id, "receive_form", {
    id: jobs[0]?.id,
    data: { from: "page", questions: QUESTIONS },
  });
}

/** Gives each job of a page a form with one question, which the person did not answer. */
export async function askTravel(page: Page, id: string): Promise<readonly string[]> {
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  const questions = QUESTIONS.filter(({ label }) => label === "Are you willing to travel?");
  for (const job of jobs) {
    await askCore(page, id, "receive_form", { id: job.id, data: { from: "page", questions } });
  }
  return jobs.map((job) => job.id);
}

/** Prepares jobs, and waits until the app is done with them. */
export async function prepareJobs(page: Page, id: string, ids: readonly string[]): Promise<void> {
  await askCore(page, id, "happen", { ids, happened: { event: "prepare" } });
  await expect
    .poll(
      async () => {
        const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string; state: string }[] };
        return jobs.filter((job) => ids.includes(job.id) && job.state === "preparing").length;
      },
      { timeout: 20_000 },
    )
    .toBe(0);
}
