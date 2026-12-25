import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { bring, openReview } from "./drafts";

const button = (page: Page | Locator, name: string): Locator =>
  page.getByRole("button", { name, exact: true });
const job = (page: Page, name: string): Locator => page.getByRole("article", { name, exact: true });
const field = (list: Page | Locator, name: string): Locator =>
  list.getByRole("textbox", { name, exact: true });

async function choose(page: Page, menu: Locator, item: string): Promise<void> {
  await menu.click();
  await page.getByRole("menuitem", { name: item, exact: true }).click();
}

/** Opens an invented person with both languages side by side. */
async function openBoth(page: Page, person: string): Promise<void> {
  await page.goto(`/?page=${randomUUID()}&person=${person}`);
  await choose(page, button(page, "Languages"), "Both side by side");
  await expect(button(page, "Only one language")).toBeVisible();
}

/** Shows only what has no text in a language. */
async function filter(page: Page, name: RegExp): Promise<void> {
  await page.getByRole("combobox", { name: "Lines on the page" }).click();
  await page.getByRole("option", { name }).click();
}

test("a person starts a second language, and a new line gets both texts", async ({ page }) => {
  await page.goto(`/?page=${randomUUID()}&person=ben-carter`);
  await choose(page, button(page, "Languages"), "Also write in Spanish");
  const first = job(page, "Full stack developer");
  await expect(field(first, "Your position, Spanish")).toHaveValue("");
  await expect(field(first, "Your position, Spanish")).toHaveAttribute("lang", "es");

  await field(first, "What you did, English").last().press("Enter");
  await page.keyboard.type("Wrote the guide for new people");
  await page.keyboard.press("Tab");
  const spanish = field(first, "What you did, Spanish").last();
  await expect(spanish).toBeFocused();
  await page.keyboard.type("Escribí la guía");
  await expect(field(first, "What you did, English").last()).toHaveValue("Wrote the guide for new people");
  await expect(spanish).toHaveValue("Escribí la guía");

  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowUp");
  await expect(field(first, "What you did, Spanish").nth(-2)).toBeFocused();
});

test("an empty text goes away alone, and the line goes with the last one", async ({ page }) => {
  await openBoth(page, "mariana-lopez");
  const list = page.getByRole("article").first();
  const spanish = field(list, "What you did, Spanish");
  const english = field(list, "What you did, English");
  const count = await spanish.count();
  await english.first().fill("");
  await page.keyboard.press("Tab");
  await expect(english.first()).toHaveValue("");
  await expect(spanish).toHaveCount(count);
  await expect(spanish.first()).not.toHaveValue("");
  await spanish.first().fill("");
  await page.keyboard.press("Tab");
  await expect(spanish).toHaveCount(count - 1);
});

test("only what is missing is on the page, and a line stays while the person writes it", async ({ page }) => {
  await openBoth(page, "daniela-ortiz");
  await filter(page, /Without English/u);
  const missing = page.getByRole("textbox", { name: /, English$/u }).and(page.locator("[placeholder]"));
  const lines = field(page, "What you did, English");
  await expect(lines).toHaveCount(3);
  await expect(field(page, "Your name")).toHaveCount(0);
  await expect(button(page, "Add a job")).toHaveCount(0);
  await expect(missing.last()).toHaveAttribute("placeholder", "The same as in Spanish");
  await lines.first().focus();
  await page.keyboard.type("Closed the books each month");
  await page.keyboard.press("Enter");
  await expect(lines).toHaveCount(3);
  await expect(lines.first()).toHaveValue("Closed the books each month");
  await expect(page.getByRole("combobox", { name: "Lines on the page" })).toContainText("(3)");
  await filter(page, /Everything/u);
  await expect(field(page, "Your name")).toBeVisible();
});

test("a note goes to the place of the missing text", async ({ page }) => {
  await page.goto(`/?page=${randomUUID()}&person=daniela-ortiz`);
  await button(page, "Write it in English").first().click();
  const focused = page.locator("textarea:focus");
  await expect(focused).toHaveAttribute("lang", "en");
  await expect(focused).toHaveValue("");
  await expect(button(page, "Write it in English")).toHaveCount(0);
});

test("two lines that say the same become one, and one undo takes it back", async ({ page }) => {
  const id = randomUUID();
  const cv = (language: string, skill: string): string =>
    JSON.stringify({ basics: { name: "Elena Prado", summary: language }, skills: [{ name: skill }] });
  await bring(page, id, "one.json", cv("Cashier who likes busy stores and clear shelves.", "Inventory"));
  await bring(page, id, "two.json", cv("Cajera que disfruta las tiendas con mucha gente.", "Inventarios"));
  await page.goto(`/?page=${id}`);
  await choose(page, button(page, "Languages"), "Both side by side");
  const skills = page.getByRole("region", { name: "Skills" });
  const english = field(skills, "A skill, English");
  const spanish = field(skills, "A skill, Spanish");
  await expect(english).toHaveCount(2);
  await choose(page, button(skills, "Choose the text in Spanish"), "Inventarios");
  await expect(english).toHaveCount(1);
  await expect(english).toHaveValue("Inventory");
  await expect(spanish).toHaveValue("Inventarios");
  await expect(spanish).toBeFocused();
  await button(page, "Undo").click();
  await expect(english).toHaveCount(2);
});

test("the two languages fit beside the original text and have no serious problem", async ({ page }) => {
  await openReview(page);
  await choose(page, button(page, "Languages"), "Also write in Spanish");
  for (const width of [1440, 1024, 640]) {
    await page.setViewportSize({ width, height: 900 });
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow).toBe(0);
    const { violations } = await new AxeBuilder({ page }).analyze();
    expect(violations.filter(({ impact }) => impact === "serious" || impact === "critical")).toEqual([]);
  }
});
