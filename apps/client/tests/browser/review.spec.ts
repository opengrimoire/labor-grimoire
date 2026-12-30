import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { openAgain } from "./again";
import { bring, LATER_CV, openReview } from "./drafts";

const field = (page: Page, name: string): Locator => page.getByRole("textbox", { name, exact: true });
const button = (page: Page | Locator, name: string): Locator =>
  page.getByRole("button", { name, exact: true });
const original = (page: Page): Locator => page.getByRole("region", { name: "Original", exact: true });
const marked = (page: Page): Locator => original(page).locator("mark");
const unplaced = (page: Page): Locator =>
  original(page).getByRole("list", { name: "Not placed" }).getByRole("listitem");

/** The question in the margin with a text. */
const question = (page: Page, text: string): Locator =>
  page.locator("[data-question]").filter({ hasText: text });

test("the text of the file stands beside the draft, and each one leads to the other", async ({ page }) => {
  await openReview(page);
  await field(page, "Company").first().focus();
  await expect(marked(page)).toHaveText(["Lumbre 2020 - 2022", "Varela"]);
  await original(page).getByText("Counted the stock each month").click();
  await expect(page.getByRole("textbox", { name: "What you did" }).nth(2)).toBeFocused();
  await expect(marked(page)).toHaveText(["Counted the stock each month"]);
  await original(page).getByText("nora.quintana@example.com").click();
  await expect(button(question(page, "Email:"), "Use")).toBeInViewport();
  await original(page).getByText("On request").last().click();
  await expect(unplaced(page).last().getByRole("button", { pressed: true })).toHaveText("On request");
});

test("two names that are the other way around are swapped, in one job or in all", async ({ page }) => {
  await openReview(page);
  const companies = field(page, "Company");
  await expect(companies.nth(0)).toHaveValue("Varela");
  await button(companies.nth(1).locator("xpath=ancestor::article"), "Swap the two names").click();
  await expect(companies.nth(1)).toHaveValue("Almena");
  await expect(companies.nth(0)).toHaveValue("Varela");
  await expect(button(page, "Swap the two names")).toHaveCount(1);
  await button(page, "Undo").click();
  await expect(companies.nth(1)).toHaveValue("Robledal");
  await button(page, "Swap everywhere").click();
  await expect(companies.nth(0)).toHaveValue("Lumbre");
  await expect(companies.nth(1)).toHaveValue("Almena");
  await expect(page.getByText("The two names may be swapped.")).toHaveCount(0);
  await expect(field(page, "What you studied")).toHaveValue("Dalia 7");
  await expect(page.getByText("This name may belong in the other field.")).toHaveCount(0);
});

test("confirming all the drafts leaves the contact details and the rest of the text open", async ({
  page,
}) => {
  await openReview(page);
  await button(page, "Confirm all").click();
  await expect(button(page, "Confirm all")).toHaveCount(0);
  await expect(field(page, "Email")).toHaveValue("");
  await expect(unplaced(page)).toHaveCount(2);

  await button(question(page, "Email:"), "Use").click();
  await expect(field(page, "Email")).toHaveValue("nora.quintana@example.com");
  await button(question(page, "Phone:"), "Leave out").click();
  await expect(question(page, "Phone:")).toHaveCount(0);
  await expect(field(page, "Phone")).toHaveValue("");

  await button(unplaced(page).first(), "Put it in").click();
  await page.getByRole("menuitem", { name: "More about you" }).click();
  await expect(page.getByRole("textbox", { name: "Something true about you" })).toHaveValue(
    "Mountain bikes and old radios",
  );
  await openAgain(page);
  await expect(unplaced(page)).toHaveCount(1);
  await button(unplaced(page), "Leave out").click();
  await expect(original(page).getByText("Not placed")).toHaveCount(0);

  await button(original(page), "Hide").click();
  await expect(original(page)).toHaveCount(0);
  await expect(button(page, "Show the original")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(original(page)).toBeFocused();
  await button(original(page), "Done").click();
  await expect(original(page)).toHaveCount(0);
  await expect(button(page, "Show the original")).toHaveCount(0);
  await expect(question(page, "Name:")).toHaveCount(0);
});

test("a later CV asks about what it says in another way", async ({ page }) => {
  const id = await openReview(page);
  await button(page, "Confirm all").click();
  await expect(button(page, "Confirm all")).toHaveCount(0);
  await bring(page, id, "nora-later.txt", LATER_CV);
  await openAgain(page);
  await button(question(page, "2024"), "Use").click();
  await expect(page.getByRole("article", { name: "Lumbre" }).getByText("2024")).toBeVisible();
  await button(question(page, "B2"), "Leave out").click();
  await expect(question(page, "B2")).toHaveCount(0);
  await original(page).getByRole("combobox").click();
  await page.getByRole("option", { name: "nora.txt" }).click();
  await expect(original(page).getByText("English: B1")).toBeVisible();
});

for (const width of [1440, 1024, 640]) {
  test(`the review has no accessibility problem at ${String(width)} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await openReview(page);
    await field(page, "Company").last().focus();
    const { violations } = await new AxeBuilder({ page }).analyze();
    expect(violations.map(({ id }) => id)).toEqual([]);
    const isWide = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
    expect(isWide).toBe(false);
  });
}
