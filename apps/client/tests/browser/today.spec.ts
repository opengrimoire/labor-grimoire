import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { askCore, askTravel, prepareJobs } from "./forms";
import { addJobs } from "./postings";
import { showPage } from "./shell";

const job = (title: string, company: string): string =>
  `${title}\nCompany: ${company}\n\nRequirements\n- Experience with Python\n`;
const TEXTS = [job("Baker", "Pan Nube"), job("Cashier", "Tienda Luna"), job("Driver", "Rutas del Sur")];

const part = (page: Page, name: string): Locator => page.getByRole("region", { name, exact: true });
const heading = (page: Page, name: string): Locator => page.getByRole("heading", { level: 1, name });
const today = (page: Page): Locator => page.getByRole("tab", { name: /^Today/u });
const button = (page: Page, name: string): Locator => page.getByRole("button", { name, exact: true });

/** Opens the app with prepared jobs that ask the same question. The newest one, the driver, is first. */
async function open(page: Page): Promise<{ id: string; ids: readonly string[] }> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, TEXTS);
  const ids = await askTravel(page, id);
  await prepareJobs(page, id, ids);
  await page.reload();
  await expect(heading(page, "Today")).toBeVisible();
  return { id, ids };
}

/** Says yes to the only question of the page. */
async function answer(page: Page): Promise<void> {
  await part(page, "Questions")
    .getByRole("button", { name: /^Are you willing to travel/u })
    .click();
  await part(page, "Questions").getByRole("combobox").click();
  await page.getByRole("option", { name: "Yes", exact: true }).click();
}

test("one answer is for every application that asks, and its row stays until the person leaves", async ({
  page,
}) => {
  await open(page);
  const questions = part(page, "Questions");
  await expect(today(page)).toHaveText(/Today\s*1$/u);
  await expect(questions).toContainText("Asked by");
  for (const name of ["Baker, Pan Nube", "Cashier, Tienda Luna", "Driver, Rutas del Sur"])
    await expect(questions.getByRole("button", { name })).toBeVisible();
  await answer(page);
  await expect(part(page, "Ready to send").getByRole("listitem")).toHaveCount(3);
  await expect(today(page)).toHaveText(/Today\s*3$/u);
  await expect(questions).toContainText("Yes");
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(false);
  await showPage(page, "Profile");
  await today(page).click();
  await expect(part(page, "Ready to send")).toBeVisible();
  await expect(questions).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(questions).toBeVisible();
  await expect(part(page, "Ready to send")).toHaveCount(0);
  await expect(heading(page, "Today")).toBeVisible();
});

test("a review goes from one application to the next with the keyboard", async ({ page }) => {
  await open(page);
  await answer(page);
  await part(page, "Ready to send").getByRole("button", { name: "Review" }).click();
  const review = page.getByRole("group", { name: "Review" });
  await expect(heading(page, "Driver")).toBeVisible();
  await expect(review).toHaveText(/1\s+of\s+3/u);
  await page.keyboard.press("Alt+ArrowRight");
  await expect(heading(page, "Cashier")).toBeFocused();
  await page.keyboard.press("Alt+ArrowRight");
  await expect(heading(page, "Baker")).toBeVisible();
  await page.keyboard.press("Alt+ArrowRight");
  await expect(review).toHaveText(/3\s+of\s+3/u);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(heading(page, "Cashier")).toBeVisible();

  await button(page, "Answers").click();
  await button(page, "I sent it").click();
  const next = page.getByRole("button", { name: "Next application" }).last();
  await expect(next).toBeVisible();
  await expect(button(page, "I sent it")).toHaveCount(0);
  await next.click();
  await expect(heading(page, "Baker")).toBeVisible();
  await page.getByRole("main").getByRole("button", { name: "Today", exact: true }).click();
  await expect(part(page, "Ready to send").getByRole("listitem")).toHaveCount(2);
});

test("a letter that a form asks for, and files that could not be made, are on the page", async ({ page }) => {
  const { id, ids } = await open(page);
  const questions = [{ section: "", label: "Cover letter", input: "file" }];
  await askCore(page, id, "receive_form", { id: ids[0], data: { from: "page", questions } });
  await askCore(page, id, "change", {
    changes: [{ change: "write_detail", detail: "name", text: "Ben Carter \u{1F9C1}" }],
    writing: null,
  });
  await prepareJobs(page, id, ids.slice(1, 2));
  await page.reload();
  await expect(part(page, "Files not made")).toContainText("A PDF cannot show one of the characters");
  await expect(
    part(page, "Files not made").getByRole("button", { name: "Make the files again" }),
  ).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  const letter = part(page, "Letters to finish").getByRole("button", { name: /^Driver/u });
  await letter.click();
  await expect(page.getByRole("textbox", { name: "Why this company" })).toBeVisible();
  await page.getByRole("main").getByRole("button", { name: "Today", exact: true }).click();
  await expect(letter).toBeFocused();
});

test("without a job the profile is first, and an empty page says that nothing waits", async ({ page }) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await expect(page.getByRole("tab", { name: "Profile" })).toHaveAttribute("aria-selected", "true");
  await expect(today(page)).toHaveText("Today");
  await today(page).click();
  await expect(page.getByText("Nothing needs your attention now.")).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

for (const width of [1440, 640, 480])
  test(`the page has no problem of access and fits at ${String(width)} px`, async ({ page }) => {
    await open(page);
    await page.setViewportSize({ width, height: 900 });
    await expect(part(page, "Questions")).toBeVisible();
    const { violations } = await new AxeBuilder({ page }).analyze();
    expect(violations.map(({ id, nodes }) => [id, nodes.map(({ target }) => target)])).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
  });

test("an application that waits too long for an answer comes back, until the person says something", async ({
  page,
}) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, TEXTS);
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  // The driver is the newest job, and it stays in the list.
  const ids = jobs.slice(1).map((job) => job.id);
  await askCore(page, id, "happen", { ids, happened: { event: "send", on: "2026-01-05" } });
  await page.reload();
  const again = part(page, "Follow up");
  await expect(today(page)).toHaveText(/Today\s*2$/u);
  const baker = again.getByRole("listitem").filter({ hasText: "Baker" });
  await expect(baker).toContainText("Sent on Jan 5, 2026");
  const axe = await new AxeBuilder({ page }).analyze();
  expect(axe.violations).toEqual([]);

  await baker.getByRole("button", { name: "I followed up today" }).click();
  await expect(baker).toHaveCount(0);
  await expect(today(page)).toHaveText(/Today\s*1$/u);
  await expect(heading(page, "Today")).toBeFocused();
  await page.keyboard.press("ControlOrMeta+Z");
  await expect(baker).toBeVisible();

  await baker.getByRole("button", { name: "Sent", exact: true }).click();
  await page.getByRole("menuitem", { name: "They did not reply" }).click();
  await expect(baker).toHaveCount(0);
  await again.getByRole("button", { name: "Sent", exact: true }).click();
  await page.getByRole("menuitem", { name: "Do not remind me" }).click();
  await expect(again).toHaveCount(0);
  await expect(page.getByText("Nothing needs your attention now.")).toBeVisible();
});
