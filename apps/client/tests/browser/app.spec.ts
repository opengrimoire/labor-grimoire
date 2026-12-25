import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test("the choices of the user change the page at once", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("combobox", { name: "Theme" }).click();
  await page.getByRole("option", { name: "Dark" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.getByRole("combobox", { name: "Language" }).click();
  await page.getByRole("option", { name: "Español" }).click();
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await expect(page.getByRole("button", { name: "Perfil" })).toBeVisible();
});

test("a narrow window has a menu, and a change of width keeps the text", async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 560 });
  await page.goto("/");
  await page.getByRole("button", { name: "Start without a CV" }).click();
  const field = page.getByRole("textbox", { name: "Your name" });
  await field.fill("Recepcionista en Hotel Sol");
  await expect(page.getByRole("navigation")).toHaveCount(0);
  await page.setViewportSize({ width: 1200, height: 800 });
  await expect(page.getByRole("navigation")).toBeVisible();
  await expect(field).toHaveValue("Recepcionista en Hotel Sol");
  await page.setViewportSize({ width: 800, height: 560 });
  await page.getByRole("button", { name: "Menu" }).click();
  await page.getByRole("button", { name: "Settings" }).click();
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  await expect(page.getByRole("navigation")).toHaveCount(0);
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

for (const theme of ["light", "dark"] as const) {
  test(`every page is accessible in the ${theme} theme`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await page.goto("/");
    for (const name of ["Profile", "Settings"]) {
      await page.getByRole("button", { name }).click();
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(violations.map(({ id, nodes }) => [id, nodes.map(({ html }) => html)])).toEqual([]);
    }
  });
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
