import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/#pieces");
});

test("a select works with the keyboard alone", async ({ page }) => {
  const field = page.getByRole("combobox", { name: "State" });
  await field.focus();
  await page.keyboard.press("t");
  await expect(page.getByRole("listbox")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(field).toHaveText("Talking");
  await expect(field).toBeFocused();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Home");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(field).toHaveText("Talking");
});

test("a menu runs one action and gives the focus back", async ({ page }) => {
  const button = page.getByRole("button", { name: "Actions" });
  await button.focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("menuitem", { name: "Copy" })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("last")).toHaveText("Last action: delete");
  await expect(button).toBeFocused();
});

test("a press outside closes a menu, and only Escape or a button closes a dialog", async ({ page }) => {
  await page.getByRole("button", { name: "Actions" }).click();
  await page.getByRole("heading", { name: "Pieces" }).click();
  await expect(page.getByRole("menu")).toHaveCount(0);
  await page.getByRole("button", { name: "Delete everything" }).click();
  await page.mouse.click(2, 2);
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Delete everything" })).toBeFocused();
});

test("a pending button does nothing", async ({ page }) => {
  await page.getByRole("button", { name: "Reading the file" }).click({ force: true });
  await expect(page.getByTestId("last")).toHaveText("Last action: nothing");
});

test("the arrows move in a table, Enter opens and Space selects", async ({ page }) => {
  const rows = page.getByRole("grid", { name: "Jobs" }).locator("tbody tr");
  await rows.first().focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await expect(rows.nth(2)).toBeFocused();
  await page.keyboard.press("Space");
  await expect(rows.nth(2)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("last")).toHaveText("Last action: open Casa Nogal");
  await page.getByRole("button", { name: "Company" }).click();
  await expect(rows.first()).toContainText("Casa Nogal");
  await expect(page.getByRole("columnheader", { name: "Company" })).toHaveAttribute("aria-sort", "ascending");
});

test("a text area is as high as its text", async ({ page }) => {
  const field = page.getByRole("textbox", { name: "What you did" });
  const before = (await field.boundingBox())?.height ?? 0;
  await field.fill("One line\n".repeat(12));
  const after = (await field.boundingBox())?.height ?? 0;
  expect(after).toBeGreaterThan(before * 3);
  expect(await field.evaluate((element) => element.scrollHeight - element.clientHeight)).toBeLessThanOrEqual(
    1,
  );
});

test("the name of an icon button appears for the keyboard", async ({ page }) => {
  await page.getByRole("button", { name: "Disabled" }).first().scrollIntoViewIfNeeded();
  await page.getByRole("button", { name: "Reading the file" }).focus();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("tooltip")).toHaveText("Close");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("tooltip")).toHaveCount(0);
});

for (const theme of ["light", "dark"] as const) {
  test(`the pieces are accessible in the ${theme} theme`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    const problems = async (): Promise<unknown> => {
      const { violations } = await new AxeBuilder({ page }).analyze();
      return violations.map(({ id, nodes }) => [id, nodes.map(({ html }) => html)]);
    };
    expect(await problems()).toEqual([]);
    await page.getByRole("combobox", { name: "State" }).click();
    expect(await problems()).toEqual([]);
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Delete everything" }).click();
    expect(await problems()).toEqual([]);
  });
}
