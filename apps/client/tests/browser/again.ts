import type { Page } from "@playwright/test";

/** Closes the app as a person does, and opens it again. The app stores the last text before it closes. */
export async function openAgain(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        addEventListener(
          "sample:closed",
          () => {
            resolve();
          },
          { once: true },
        );
        dispatchEvent(new Event("sample:close"));
      }),
  );
  await page.reload();
}
