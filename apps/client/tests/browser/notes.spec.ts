import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { askCore } from "./forms";
import { addJobs } from "./postings";
import { showPage } from "./shell";

const JOB = "Baker\nCompany: Pan Nube\n\nRequirements\n- Experience with bread\n";
const NOTES = "Ask about the night shift.\nThe bakery closes on Mondays.";

const button = (page: Page, name: string): Locator => page.getByRole("button", { name, exact: true });
const notes = (page: Page): Locator => page.getByRole("textbox", { name: "Notes", exact: true });
const field = (page: Page, name: string): Locator => page.getByRole("textbox", { name, exact: true });

/** Opens the notes of a job, which can be sent already. */
async function open(page: Page, isSent = false): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  if (isSent) {
    const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: readonly { id: string }[] };
    await askCore(page, id, "happen", {
      ids: jobs.map((job) => job.id),
      happened: { event: "send", on: null },
    });
  }
  await showPage(page, "Jobs");
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Pan Nube" }).click();
  await button(page, "Notes").click();
  await expect(notes(page)).toBeVisible();
}

test("the notes keep their lines, stay with the job, and an undo takes them back", async ({ page }) => {
  await open(page);
  await expect(button(page, "Follow up on")).toHaveCount(0);
  await notes(page).pressSequentially(NOTES);
  await expect(notes(page)).toHaveValue(NOTES);
  await button(page, "All jobs").click();
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Pan Nube" }).click();
  await button(page, "Notes").click();
  await expect(notes(page)).toHaveValue(NOTES);
  await button(page, "Undo").click();
  await expect(notes(page)).toHaveValue("");
});

test("a contact is written with the keyboard, and one that went away comes back", async ({ page }) => {
  await open(page);
  await button(page, "Add a contact").click();
  await expect(field(page, "Name, New contact")).toBeFocused();
  await page.keyboard.type("Rosa Nieto");
  await page.keyboard.press("Enter");
  await expect(field(page, "Role, Rosa Nieto")).toBeFocused();
  await page.keyboard.type("Manager");
  await page.keyboard.press("Enter");
  await page.keyboard.type("rosa@example.com");
  await page.keyboard.press("Enter");
  await expect(field(page, "Phone, Rosa Nieto")).toBeFocused();
  await expect(field(page, "Email, Rosa Nieto")).toHaveValue("rosa@example.com");
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  await button(page, "Remove the contact: Rosa Nieto").click();
  await expect(field(page, "Name, Rosa Nieto")).toHaveCount(0);
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(false);
  await button(page, "Undo").click();
  await expect(field(page, "Name, Rosa Nieto")).toHaveValue("Rosa Nieto");
  await expect(field(page, "Role, Rosa Nieto")).toHaveValue("Manager");
});

test("the person chooses the day to follow up, or none", async ({ page }) => {
  await open(page, true);
  const day = page.getByRole("button", { name: /^Follow up on/u });
  await expect(day).toBeVisible();
  const before = await day.textContent();
  await day.click();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await expect(day).not.toHaveText(before ?? "");
  await button(page, "Undo").click();
  await expect(day).toHaveText(before ?? "");
  await button(page, "Do not remind me").click();
  await expect(button(page, "Do not remind me")).toHaveCount(0);
});

test("the notes fit in a narrow window", async ({ page }) => {
  await open(page, true);
  await button(page, "Add a contact").click();
  await page.setViewportSize({ width: 480, height: 700 });
  await expect(notes(page)).toBeVisible();
  const sheet = page.getByRole("group", { name: "Notes", exact: true });
  expect(await sheet.evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0);
});
