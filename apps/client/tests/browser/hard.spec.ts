import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { enlargeText, openResume, openReview, TWELVE_JOBS, WITHOUT_JOBS } from "./drafts";
import { addJobs, LONG_JOB, posting } from "./postings";

async function openTwoLanguages(page: Page): Promise<void> {
  await page.goto("/?person=daniela-ortiz");
  await page.getByRole("button", { name: "Languages", exact: true }).click();
  await page.getByRole("menuitem", { name: "Both side by side" }).click();
  await expect(page.getByRole("button", { name: "Only one language" })).toBeVisible();
}

async function openJobs(page: Page): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?person=ben-carter&page=${id}`);
  await addJobs(page, id, [posting("ben-carter-1"), LONG_JOB]);
  // A large text leaves no space for the navigation, which is then behind a button.
  const jobs = page.getByRole("button", { name: "Jobs", exact: true });
  if (!(await jobs.isVisible())) await page.getByRole("button", { name: "Menu", exact: true }).click();
  await jobs.click();
  await expect(page.getByRole("row")).toHaveCount(3);
}

/** The list with the bar of the selected jobs. */
async function openSelected(page: Page): Promise<void> {
  await openJobs(page);
  await page.getByRole("checkbox").nth(1).check();
  await expect(page.getByRole("button", { name: "Prepare 1" })).toBeVisible();
}

/** The job and its CV, side by side or one of them, as the window allows. */
async function openLongJob(page: Page): Promise<void> {
  await openJobs(page);
  await page.getByRole("row").nth(1).click();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
}

const CASES: readonly (readonly [string, (page: Page) => Promise<unknown>])[] = [
  ["the first page", (page) => page.goto("/")],
  ["a person without jobs", (page) => openResume(page, WITHOUT_JOBS)],
  ["a person with 12 jobs and long names", (page) => openResume(page, TWELVE_JOBS)],
  ["a CV with open questions", openReview],
  ["a profile with two languages side by side", openTwoLanguages],
  ["a list with a very long job", openSelected],
  ["an application to a very long job", openLongJob],
];

/** The elements whose text goes out of the window or out of their own box. */
function cutElements(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("button, h1, h2, h3, p, textarea, input")]
      .filter((element) => {
        const { left, right, width, height } = element.getBoundingClientRect();
        if (width <= 1 || height <= 1 || element.closest(".truncate")) return false;
        const isOutside = left < 0 || right > innerWidth + 1;
        return isOutside || element.scrollWidth > element.clientWidth + 1;
      })
      .map((element) => `${element.tagName} ${element.ariaLabel ?? element.textContent}`),
  );
}

for (const [name, open] of CASES) {
  for (const isLarge of [false, true]) {
    test(`${name} fits in every window${isLarge ? ", with text at 200%" : ""}`, async ({ page }) => {
      if (isLarge) await enlargeText(page);
      await open(page);
      for (const width of [1440, 1024, 640]) {
        await page.setViewportSize({ width, height: 900 });
        expect(await cutElements(page), String(width)).toEqual([]);
        const { violations } = await new AxeBuilder({ page }).analyze();
        const serious = violations.filter(({ impact }) => impact === "serious" || impact === "critical");
        expect(serious, String(width)).toEqual([]);
      }
    });
  }
}
