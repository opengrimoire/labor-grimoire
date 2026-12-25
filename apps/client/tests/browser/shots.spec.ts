import { homedir } from "node:os";
import path from "node:path";
import { test } from "@playwright/test";

/** Screenshots are only for the eyes of a developer, so they stay outside the repository. */
const FOLDER = process.env["LG_SHOTS"] ?? path.join(homedir(), ".cache/labor-grimoire/shots");
const WIDTHS = [1440, 1024, 640];

for (const width of WIDTHS) {
  for (const theme of ["light", "dark"] as const) {
    for (const [language, locale] of [
      ["en", "en-US"],
      ["es", "es-MX"],
    ] as const) {
      test(`start ${String(width)} ${theme} ${language}`, async ({ browser }) => {
        const context = await browser.newContext({
          colorScheme: theme,
          locale,
          viewport: { width, height: 900 },
        });
        const page = await context.newPage();
        await page.goto("/");
        await page.screenshot({ path: path.join(FOLDER, `start-${String(width)}-${theme}-${language}.png`) });
        await context.close();
      });
    }

    test(`pieces ${String(width)} ${theme}`, async ({ browser }) => {
      const context = await browser.newContext({ colorScheme: theme, viewport: { width, height: 900 } });
      const page = await context.newPage();
      await page.goto("/#pieces");
      await page.screenshot({
        path: path.join(FOLDER, `pieces-${String(width)}-${theme}.png`),
        fullPage: true,
      });
      await context.close();
    });
  }
}
