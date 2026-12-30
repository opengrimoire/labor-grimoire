import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { en } from "../../src/lib/texts/en";
import { closeSettings, openSettings, showPage } from "./shell";

const SECTIONS = Object.values(en.settings.sections);

test("the choices of the user change the page at once", async ({ page }) => {
  await page.goto("/");
  await openSettings(page);
  const theme = page.getByRole("group", { name: "Theme" }).getByRole("button", { name: "Dark" });
  await theme.click();
  await expect(theme).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.getByRole("group", { name: "Language" }).getByRole("button", { name: "Español" }).click();
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await closeSettings(page);
  await expect(page.getByRole("tab", { name: "Perfil" })).toBeVisible();
});

test("a change of width keeps the text, and a narrow window keeps every tab", async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 560 });
  await page.goto("/");
  await page.getByRole("button", { name: "Start without a CV" }).click();
  const field = page.getByRole("textbox", { name: "Your name" });
  await field.fill("Recepcionista en Hotel Sol");
  for (const width of [1200, 480]) {
    await page.setViewportSize({ width, height: 800 });
    await expect(field).toHaveValue("Recepcionista en Hotel Sol");
    for (const tab of await page.getByRole("tab").all()) await expect(tab).toBeInViewport({ ratio: 1 });
  }
  await expect(page.getByRole("tab")).toHaveCount(4);
});

test("the tabs open, close and come back with the keyboard", async ({ page }) => {
  await page.goto("/");
  const tabs = page.getByRole("tab");
  const open = page.getByRole("tab", { selected: true });
  await expect(tabs).toHaveCount(4);
  await page.keyboard.press("Alt+3");
  await expect(open).toHaveText("Find");
  await page.keyboard.press("Control+w");
  await expect(tabs).toHaveCount(3);
  await page.keyboard.press("Control+Shift+t");
  await expect(open).toHaveText("Find");
  await page.keyboard.press("Control+t");
  await page.keyboard.type("Jobs");
  await page.keyboard.press("Enter");
  await expect(tabs).toHaveCount(5);
  await expect(open).toHaveText("Jobs");
  await page.keyboard.press("Control+Tab");
  await expect(open).toHaveText("Today");
  await page.keyboard.press("Control+,");
  await expect(page.getByRole("dialog", { name: "Settings" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("the first page says why nothing is kept", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("alert").first()).toHaveText("");
  for (const [reason, text] of [
    ["newer", "Update the app"],
    ["damaged", "cannot read your data"],
    ["full", "disk is full"],
    ["folder", "cannot use its folder"],
  ] as const) {
    await page.goto(`/?not_kept=${reason}`);
    await expect(page.getByRole("alert").first()).toContainText(text);
  }
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
});

/** Goes to each place and checks it in one theme. */
async function checkPlaces(
  page: Page,
  colorScheme: "light" | "dark",
  names: readonly string[],
  go: (page: Page, name: string) => Promise<void>,
): Promise<void> {
  await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
  await page.goto("/");
  for (const name of names) {
    await go(page, name);
    const { violations } = await new AxeBuilder({ page }).analyze();
    const problems = violations.map(({ id, nodes }) => [id, nodes.map(({ html }) => html)]);
    expect(problems, name).toEqual([]);
  }
}

for (const theme of ["light", "dark"] as const) {
  test(`every page is accessible in the ${theme} theme`, ({ page }) =>
    checkPlaces(page, theme, ["Today", "Jobs", "Find", "Profile"], showPage));
  test(`the settings are accessible in the ${theme} theme`, ({ page }) =>
    checkPlaces(page, theme, SECTIONS, openSettings));
}

test("a window with something that is not saved asks before it closes", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start without a CV" }).click();
  let isFull = true;
  await page.route("**/core", async (route) => {
    const { command } = route.request().postDataJSON() as { command: string };
    if (isFull && command === "change")
      await route.fulfill({ status: 422, json: { kind: "not_kept", detail: "full" } });
    else await route.continue();
  });
  const name = page.getByRole("textbox", { name: "Your name" });
  await name.fill("Elena Prado");
  await expect(page.getByRole("alert").first()).toContainText("disk is full");
  const close = (): Promise<unknown> => page.evaluate(() => dispatchEvent(new Event("sample:close")));
  await close();
  const question = page.getByRole("dialog", { name: "Close without saving everything?" });
  await expect(question).toContainText("disk is full");
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  await question.getByRole("button", { name: "Keep it open" }).click();
  await expect(question).toHaveCount(0);
  await expect(name).toHaveValue("Elena Prado");
  isFull = false;
  await page.getByRole("textbox", { name: "Email", exact: true }).fill("elena@example.org");
  await expect(page.getByRole("alert").first()).toHaveText("");
  await expect(name).toHaveValue("Elena Prado");
});
