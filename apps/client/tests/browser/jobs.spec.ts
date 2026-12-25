import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { paste, posting } from "./postings";

const field = (page: Page): Locator => page.getByRole("textbox", { name: "Paste the text of a job here" });
const rows = (page: Page): Locator => page.getByRole("grid", { name: "Jobs" }).locator("tbody tr");
const heading = (page: Page, name: string): Locator => page.getByRole("heading", { level: 1, name });

const CASHIER =
  "Cashier\nTienda Luna\nPuebla\n\nRequirements\n- Two years of experience with a cash register\n";
const BAKER = "Baker\nPan Nube\nToluca\n\nRequirements\n- Can start at 5 in the morning\n";

async function open(page: Page): Promise<void> {
  await page.goto(`/?page=${randomUUID()}&person=ben-carter`);
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(field(page)).toBeVisible();
}

test("a pasted job is in the list at once, also when the focus is not in the field", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await field(page).focus();
  await paste(page, BAKER);
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText("Baker");
  await expect(field(page)).toHaveValue("");
  await page.reload();
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(rows(page)).toHaveCount(2);
});

test("the text of a job that is there already opens it", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await field(page).fill(CASHIER);
  await page.getByRole("button", { name: "Add the job" }).click();
  await expect(heading(page, "Cashier")).toBeVisible();
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.getByRole("button", { name: "All jobs" }).click();
  await expect(rows(page)).toHaveCount(1);
  await expect(field(page)).toHaveValue("");
});

test("an address, and a text without a job, say what to do and stay in the field", async ({ page }) => {
  await open(page);
  await field(page).focus();
  await paste(page, "https://example.com/jobs/12");
  await expect(page.getByText("This is only an address.")).toBeVisible();
  await expect(field(page)).toHaveValue("https://example.com/jobs/12");
  await field(page).fill("a".repeat(100_001));
  await expect(page.getByText("This is only an address.")).toHaveCount(0);
  await page.getByRole("button", { name: "Add the job" }).click();
  await expect(page.getByText("This text is much longer than a job.")).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
});

test("a job is opened and removed with the keyboard, and undo brings it back", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await paste(page, BAKER);
  await expect(rows(page)).toHaveCount(2);
  await rows(page).first().focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(heading(page, "Cashier")).toBeVisible();
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await rows(page).first().focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem", { name: "Remove" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toBeFocused();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText("Baker");
});

test("the keyboard goes back to the row of the job", async ({ page }) => {
  await open(page);
  await paste(page, CASHIER);
  await expect(rows(page)).toHaveCount(1);
  await paste(page, BAKER);
  await expect(rows(page)).toHaveCount(2);
  await rows(page).last().focus();
  await page.keyboard.press("Enter");
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.getByRole("button", { name: "All jobs" }).focus();
  await page.keyboard.press("Enter");
  await expect(rows(page).last()).toBeFocused();
});

test("a text that is added twice at once is one job, and the list stays", async ({ page }) => {
  await open(page);
  await field(page).fill(CASHIER);
  await page.getByRole("button", { name: "Add the job" }).dblclick();
  await expect(rows(page)).toHaveCount(1);
  await expect(field(page)).toHaveValue("");
  await expect(heading(page, "Cashier")).toHaveCount(0);
});

test("undo on the page of the jobs goes to the profile when the last step was there", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  const name = page.getByRole("textbox", { name: "Your name", exact: true });
  await name.fill("Ben Carter Jr.");
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(name).toHaveValue("Ben Carter");
});

test("the list and the page of a job have no accessibility problem", async ({ page }) => {
  await open(page);
  await paste(page, posting("ben-carter-1"));
  await expect(rows(page)).toHaveCount(1);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await rows(page).first().click();
  await expect(heading(page, "Developer Advocate, Payments Platform")).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});
