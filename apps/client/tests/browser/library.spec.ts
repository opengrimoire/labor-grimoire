import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { openAgain } from "./again";

const answers = (page: Page): Locator => page.getByRole("list", { name: "Answers for forms" });
/** A question with its answer, before the person opens it. */
const line = (page: Page, question: string): Locator =>
  answers(page).getByRole("button", { name: new RegExp(`^${question}`) });

async function open(page: Page): Promise<void> {
  await page.goto(`/?page=${randomUUID()}&person=ben-carter`);
  await expect(answers(page)).toBeVisible();
}

/** Chooses an option of one of our own lists. */
async function choose(page: Page, list: string, option: string): Promise<void> {
  await answers(page).getByRole("combobox", { name: list }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

test("an answer is written once, stays after a reload, and undo takes it back", async ({ page }) => {
  await open(page);
  const question = "When can you start\\?";
  await line(page, question).click();
  await choose(page, "When can you start?", "In two weeks");
  await expect(line(page, question)).toContainText("2 weeks");
  await openAgain(page);
  await expect(line(page, question)).toContainText("2 weeks");

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(line(page, question)).toContainText("Answer");
  await page.getByRole("button", { name: "Do it again" }).click();
  await expect(line(page, question)).toContainText("2 weeks");
});

test("a salary is an answer only with its currency, period and taxes", async ({ page }) => {
  await open(page);
  const question = "Expected salary";
  await line(page, question).click();
  const amount = answers(page).getByRole("textbox", { name: "Amount" });
  await expect(amount).toBeFocused();
  await amount.fill("lots");
  await amount.press("Enter");
  await expect(answers(page).getByText("Write only the amount")).toBeVisible();
  await amount.fill("95,000.50");
  await amount.press("Enter");
  await expect(answers(page).getByText("Choose whether it is before or after taxes.")).toBeVisible();
  await choose(page, "Taxes", "before taxes");
  await expect(line(page, question)).toContainText("95,000.50 USD");
});

test("Escape leaves a question as it was, and the keyboard stays on it", async ({ page }) => {
  await open(page);
  await line(page, "Expected salary").press("Enter");
  await answers(page).getByRole("textbox", { name: "Amount" }).fill("10");
  await page.keyboard.press("Escape");
  await expect(line(page, "Expected salary")).toBeFocused();
  await expect(line(page, "Expected salary")).toContainText("Answer");
});

test("the questions have no serious problem of accessibility", async ({ page }) => {
  await open(page);
  await line(page, "Expected salary").click();
  const { violations } = await new AxeBuilder({ page }).include("main").analyze();
  expect(violations.filter(({ impact }) => impact === "serious" || impact === "critical")).toEqual([]);
});

test("a salary that is not whole stays when the person leaves it, and says what is missing", async ({
  page,
}) => {
  await open(page);
  await line(page, "Expected salary").click();
  const amount = answers(page).getByRole("textbox", { name: "Amount" });
  await amount.fill("95000");
  await line(page, "When can you start\\?").click();
  await expect(amount).toHaveValue("95000");
  await expect(answers(page).getByText("Choose whether it is before or after taxes.")).toBeVisible();
  // Escape in an open list closes only the list.
  await answers(page).getByRole("combobox", { name: "Currency" }).press("Enter");
  await expect(page.getByRole("option", { name: "USD, US Dollar" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("option")).toHaveCount(0);
  await expect(amount).toHaveValue("95000");
});

test("an answer that cannot be stored stays on the screen, and can be given again", async ({ page }) => {
  let isBroken = true;
  await page.route("**/core", async (route) => {
    const { command } = route.request().postDataJSON() as { command: string };
    if (command === "change_library" && isBroken)
      await route.fulfill({ status: 422, json: { kind: "refused", detail: "unfit" } });
    else await route.continue();
  });
  await open(page);
  await line(page, "Expected salary").click();
  const amount = answers(page).getByRole("textbox", { name: "Amount" });
  await amount.fill("95000");
  await choose(page, "Taxes", "before taxes");
  await expect(page.getByText("The last change was not saved.")).toBeVisible();
  await expect(amount).toHaveValue(/^95,?000/u);

  isBroken = false;
  await amount.press("Enter");
  await expect(line(page, "Expected salary")).toContainText("95,000");
});

test("a new paragraph waits for the person while they look at another page", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Write who you are" }).click();
  const text = page.getByRole("textbox", { name: "Who you are", exact: true });
  await text.fill("I build tools for people who grow food.");
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await expect(text).toHaveCount(0);
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  await expect(text).toHaveValue("I build tools for people who grow food.");
});
