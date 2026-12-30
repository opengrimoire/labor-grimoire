import { expect, test, type Page } from "@playwright/test";
import { openSettings } from "./shell";

/** Opens the settings of a new page. */
async function settings(page: Page): Promise<void> {
  await page.goto("/");
  await openSettings(page, "Browser extension");
}

test("the app prepares the extension and says how to load it", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await settings(page);
  const part = page.getByRole("region", { name: "Browser extension" });
  await expect(part.getByRole("listitem").filter({ hasText: "Google Chrome" })).toContainText(
    "Not connected",
  );
  await expect(part.getByText("Developer mode")).toHaveCount(0);

  await part.getByRole("button", { name: "Prepare the extension" }).click();
  const brave = part.getByRole("listitem").filter({ hasText: /^\s*Brave/u });
  await expect(brave).toContainText("Load the extension in this browser.");
  await expect(part.getByText("Developer mode")).toBeVisible();
  // Nothing is left that the app can do by itself.
  await expect(part.getByRole("button", { name: "Prepare the extension" })).toHaveCount(0);

  await part.getByRole("button", { name: "Copy brave://extensions" }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("brave://extensions");
  await part.getByRole("button", { name: "Copy the folder path" }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/labor-grimoire$/u);
});

test("a folder that cannot be written does not look like a connected browser", async ({ page }) => {
  await settings(page);
  const add = page.getByRole("button", { name: "Prepare the extension" });
  await expect(add).toBeVisible();
  await page.route("**/core", async (route) => {
    const isConnecting = route.request().postData()?.includes("connect_browsers") ?? false;
    if (isConnecting) await route.fulfill({ status: 422, json: { kind: "not_kept", detail: "full" } });
    else await route.fallback();
  });
  await add.click();
  await expect(page.getByRole("status").filter({ hasText: "extension" })).toContainText(
    "could not write the extension",
  );
  // The person looked at another window, and still has to read it.
  const looked = page.waitForResponse("**/core");
  await page.evaluate(() => globalThis.dispatchEvent(new Event("focus")));
  await (await looked).finished();
  await expect(page.getByRole("status").filter({ hasText: "extension" })).toContainText(
    "could not write the extension",
  );
  await expect(add).toBeEnabled();
});

test("nothing is offered while the app keeps nothing", async ({ page }) => {
  await page.goto("/?not_kept=full");
  await openSettings(page);
  await expect(page.getByRole("button", { name: "Your data" })).toBeVisible();
  await expect(page.getByText("Browser extension")).toHaveCount(0);
});

test("the steps come back for a browser that already spoke", async ({ page }) => {
  const seen = {
    folder: "/home/ana/extension/labor-grimoire",
    browsers: [{ browser: "edge", state: { is: "seen", on: "2026-03-10" } }],
  };
  await page.route("**/core", async (route) => {
    const isLooking = route.request().postData()?.includes('"extension"') ?? false;
    if (isLooking) await route.fulfill({ json: seen });
    else await route.fallback();
  });
  await settings(page);
  await expect(page.getByText("Connected. Last used on Mar 10, 2026")).toBeVisible();
  await expect(page.getByText("Developer mode")).toHaveCount(0);
  await page.getByRole("button", { name: "Load it again" }).click();
  await expect(page.getByText("edge://extensions")).toBeVisible();
});
