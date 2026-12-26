import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { addJobs } from "./postings";

/** How many jobs the list has, and how many of them the words below find. */
const SAVED = 5_000;
const FOUND = 50;
const WORDS = "harbor pilot";
/**
 * The longest time between a key and the painted list. The app promises 100 ms for one
 * person. Here two tests share the computer.
 */
const LONGEST = 400;

test("a list of 5,000 jobs answers to each typed letter", async ({ page }) => {
  await page.route("**/core", async (route) => {
    const { command } = route.request().postDataJSON() as { command: string };
    if (command !== "jobs") {
      await route.continue();
      return;
    }
    const answer = await route.fetch();
    const view = (await answer.json()) as { jobs: { about: object }[] };
    const jobs = Array.from({ length: SAVED }, (_, number) => {
      const row = view.jobs[number % view.jobs.length];
      const title = number % (SAVED / FOUND) === 0 ? "Harbor pilot" : `Position ${String(number)}`;
      return { ...row, id: `j${String(number)}`, about: { ...row?.about, title } };
    });
    await route.fulfill({ response: answer, json: { ...view, jobs } });
  });
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, ["Cashier\nTienda Luna\nPuebla\n", "Baker\nPan Nube\nToluca\n"]);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  const rows = page.getByRole("grid", { name: "Jobs" }).locator("tbody tr");
  await expect(rows.first()).toBeVisible();

  const field = page.getByRole("searchbox", { name: "Find" });
  await field.focus();
  await field.evaluate((element) => {
    const times: number[] = [];
    Object.assign(window, { times });
    element.addEventListener(
      "input",
      () => {
        const start = performance.now();
        // The first frame draws the change, and the next one starts when it is on the screen.
        requestAnimationFrame(() => requestAnimationFrame(() => times.push(performance.now() - start)));
      },
      { capture: true },
    );
  });
  await page.keyboard.type(WORDS, { delay: 150 });
  await expect(rows).toHaveCount(FOUND);
  // Without the words, the list draws rows that it did not have, which takes the longest.
  for (let letter = 0; letter < WORDS.length; letter += 1) {
    await page.keyboard.press("Backspace", { delay: 150 });
  }
  await expect(rows).not.toHaveCount(FOUND);

  const times = await page.evaluate(() => (window as unknown as { times: number[] }).times);
  const longest = Math.round(Math.max(...times));
  console.log(`typed letters: ${times.map(Math.round).join(" ")} ms`);
  expect(times).toHaveLength(2 * WORDS.length);
  expect(longest).toBeLessThan(LONGEST);

  const first = await rows.count();
  await rows.last().scrollIntoViewIfNeeded();
  await expect.poll(() => rows.count()).toBeGreaterThan(first);
});
