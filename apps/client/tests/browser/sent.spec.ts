import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { askCore, prepareJobs } from "./forms";
import { addJobs } from "./postings";
import { showPage } from "./shell";

const JOB = "Baker\nCompany: Pan Nube\n\nRequirements\n- Experience with bread\n";

const button = (page: Page, name: string): Locator => page.getByRole("button", { name, exact: true });
const text = (page: Page, name: string): Locator => page.getByRole("region", { name, exact: true });
const day = (page: Page): Locator => page.getByRole("button", { name: /^Sent on/u });

async function openJob(page: Page): Promise<void> {
  await showPage(page, "Jobs");
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Pan Nube" }).click();
}

/** Opens a page with one job. */
async function start(page: Page): Promise<{ id: string; job: string }> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: readonly { id: string }[] };
  return { id, job: jobs[0]?.id ?? "" };
}

test("a job that was sent shows what was sent, and not the profile of today", async ({ page }) => {
  const { id, job } = await start(page);
  await prepareJobs(page, id, [job]);
  await openJob(page);
  await button(page, "Answers").click();
  await button(page, "I sent it").click();
  await expect(page.getByRole("group", { name: "Sent", exact: true })).toBeFocused();
  await expect(text(page, "Answers")).toContainText("ben.carter@example.com");

  await askCore(page, id, "change", {
    changes: [{ change: "write_detail", detail: "name", text: "Somebody Else" }],
    writing: null,
  });
  await button(page, "All jobs").click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Pan Nube" }).click();
  await expect(text(page, "CV")).toContainText("Ben Carter CV.pdf");
  await expect(text(page, "CV")).toContainText("ben.carter@example.com");
  await expect(text(page, "CV")).not.toContainText("Somebody Else");
  await expect(button(page, "Show in the folder")).toBeVisible();
  await expect(button(page, "Save the CV")).toHaveCount(0);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);

  // One step back is the application that the person can change again.
  await button(page, "Sent").click();
  await page.getByRole("menuitem", { name: "Go back to the previous status" }).click();
  await expect(button(page, "Save the CV")).toBeVisible();
  await expect(day(page)).toHaveCount(0);
  await button(page, "Undo").click();
  await expect(text(page, "CV")).toContainText("Ben Carter CV.pdf");
});

test("the day of sending can be corrected, but not to a day that did not come", async ({ page }) => {
  const { id, job } = await start(page);
  await askCore(page, id, "happen", { ids: [job], happened: { event: "send", on: null } });
  await openJob(page);
  await expect(text(page, "CV")).toHaveText(/without a CV from the app/u);
  await expect(button(page, "Show in the folder")).toHaveCount(0);
  await button(page, "Cover letter").click();
  await expect(text(page, "Cover letter")).toHaveText(/without a letter from the app/u);

  const before = await day(page).textContent();
  await day(page).click();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator('[aria-current="date"]')).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Enter");
  await expect(day(page)).not.toHaveText(before ?? "");
  await button(page, "Undo").click();
  await expect(day(page)).toHaveText(before ?? "");
});
