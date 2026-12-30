import { expect, type Page } from "@playwright/test";

/** Shows a page of the app in its tab. */
export async function showPage(page: Page, name: string | RegExp): Promise<void> {
  await page.getByRole("tab", { name, exact: typeof name === "string" }).click();
}

/** Opens one part of the settings, over the page. */
export async function openSettings(page: Page, name: string | RegExp = "General"): Promise<void> {
  const settings = page.getByRole("dialog");
  if (!(await settings.isVisible())) {
    await page.getByRole("button", { name: /^(Settings|Ajustes)$/u }).click();
  }
  const isExact = typeof name === "string";
  await settings.getByRole("navigation").getByRole("button", { name, exact: isExact }).click();
}

/** Closes the settings. */
export async function closeSettings(page: Page): Promise<void> {
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
}
