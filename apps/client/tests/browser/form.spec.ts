import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { askCore, receiveForm } from "./forms";
import { addJobs } from "./postings";
import { showPage } from "./shell";

const JOB = [
  "Backend developer",
  "Company: Marrow Pay",
  "Austin, Texas, United States",
  "",
  "Requirements",
  "- Experience with Python",
  "",
  "Apply at https://jobs.marrowpay.example.com/backend or write to people@marrowpay.example.com",
].join("\n");

const answers = (page: Page): Locator => page.getByRole("group", { name: "Questions of the form" });
const row = (page: Page, label: string): Locator =>
  answers(page).getByRole("listitem").filter({ hasText: label });
const tab = (page: Page, name: string): Locator => page.getByRole("button", { name, exact: true });

/** Opens the answers of the job at Marrow Pay, with the form or with the usual questions. */
async function open(page: Page, hasForm = true): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  if (hasForm) await receiveForm(page, id);
  await showPage(page, "Jobs");
  await page.getByRole("grid").getByRole("row").filter({ hasText: "Marrow Pay" }).click();
  await expect(page.locator("[data-page] img")).toHaveCount(1);
  await tab(page, "Answers").click();
  await expect(answers(page)).toBeVisible();
}

test("a sure answer goes to the clipboard with one click, and a proposal only after the person uses it", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page);
  const name = row(page, "First name");
  await expect(name.getByText("Look at it before you use it.")).toBeVisible();
  await expect(name.getByRole("button", { name: /^Copy/u })).toHaveCount(0);
  await name.getByRole("button", { name: "Use", exact: true }).click();
  await name.getByRole("button", { name: "Copy: First name" }).click();
  await expect(page.getByText("The answer is copied.")).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("Ben");
});

test("an answer that the person writes is there after an undo and a redo", async ({ page }) => {
  await open(page);
  const travel = row(page, "Are you willing to travel?");
  await expect(page.getByText("Questions that need you: 2")).toBeVisible();
  await travel.getByRole("button").first().click();
  await travel.getByRole("combobox").click();
  await page.getByRole("option", { name: "Yes", exact: true }).click();
  await expect(travel.getByRole("button", { name: /^Copy/u })).toBeVisible();
  await expect(page.getByText("Questions that need you: 1")).toBeVisible();
  await tab(page, "Undo").click();
  await expect(page.getByText("Questions that need you: 2")).toBeVisible();
  await tab(page, "Do it again").click();
  await expect(page.getByText("Questions that need you: 1")).toBeVisible();
});

test("an answer to other words is only a proposal, and goes back to one when the person takes it back", async ({
  page,
}) => {
  await open(page);
  const id = new URL(page.url()).searchParams.get("page") ?? "";
  const { offers } = (await askCore(page, id, "library", { language: "en" })) as {
    offers: { key: string; kind: string }[];
  };
  const key = offers.find(({ kind }) => kind === "expected_salary")?.key;
  const value = { is: "salary", cents: 9_000_000, currency: "USD", period: "year", basis: "gross" };
  await askCore(page, id, "change_library", {
    change: { change: "add", key, value },
    language: "en",
    writing: null,
  });
  await tab(page, "CV").click();
  await tab(page, "Answers").click();
  const salary = row(page, "What is your expected annual salary?");
  const copyIt = salary.getByRole("button", { name: /^Copy/u });
  await expect(salary.getByText("Your answer to")).toBeVisible();
  await expect(copyIt).toHaveCount(0);
  await salary.getByRole("button", { name: "Use", exact: true }).click();
  await expect(copyIt).toBeVisible();
  await salary.getByRole("button", { name: /^Options/u }).click();
  await page.getByRole("menuitem", { name: "Remove the answer" }).click();
  await expect(salary.getByText("Your answer to")).toBeVisible();
  await expect(copyIt).toHaveCount(0);
});

test("the app proposes nothing for a private question or one that it does not know", async ({ page }) => {
  await open(page);
  await expect(row(page, "Gender")).toContainText("Only you can answer this, on the page.");
  await expect(row(page, "piglets")).toContainText(
    "The app does not recognize this question. Answer it on the page.",
  );
  await expect(row(page, "Gender").getByRole("button")).toHaveCount(0);
  await expect(row(page, "piglets").getByRole("button")).toHaveCount(0);
});

test("the address comes from the posting, and a text that is none stays to be corrected", async ({
  page,
}) => {
  await open(page);
  await expect(tab(page, "Open the form")).toHaveCount(0);
  await page.getByRole("button", { name: "Choose from the text: Where you apply" }).click();
  await page.getByRole("menuitem", { name: "people@marrowpay.example.com" }).click();
  await expect(tab(page, "Write the email")).toBeVisible();
  await page.getByRole("button", { name: /^Where you apply/u }).click();
  await page.getByRole("textbox", { name: "Where you apply" }).fill("call us");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert").getByText("This is not a web address")).toBeVisible();
  await page.getByRole("button", { name: /^Where you apply/u }).click();
  await page.getByRole("textbox", { name: "Where you apply" }).fill("jobs.marrowpay.example.com/backend");
  await page.keyboard.press("Enter");
  await expect(page.getByText("https://jobs.marrowpay.example.com/backend")).toHaveCount(2);
  await expect(tab(page, "Open the form")).toBeVisible();
});

test("preparing makes the files, and the page shows them without a reload", async ({ page }) => {
  await open(page, false);
  await expect(page.getByText("The app has not seen the form of this job.")).toBeVisible();
  await tab(page, "Prepare").click();
  await expect(page.getByRole("region", { name: "Files" })).toContainText("Ben Carter CV.pdf", {
    timeout: 20_000,
  });
  await expect(page.getByRole("region", { name: "Files" })).toContainText("Ben Carter CV.docx");
  await expect(tab(page, "Prepare")).toHaveCount(0);
});

test("a letter that is not ready leads to the letter", async ({ page }) => {
  await open(page);
  await row(page, "Cover letter").getByRole("button", { name: "Go to the letter" }).click();
  await expect(page.getByRole("textbox", { name: "Why this company" })).toBeVisible();
});

for (const width of [1440, 640, 480])
  test(`the answers have no problem of access and fit at ${String(width)} px`, async ({ page }) => {
    await open(page);
    await page.setViewportSize({ width, height: 900 });
    await expect(answers(page)).toBeVisible();
    const { violations } = await new AxeBuilder({ page }).analyze();
    expect(violations.map(({ id, nodes }) => [id, nodes.map(({ target }) => target)])).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
  });
