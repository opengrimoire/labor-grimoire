import { randomUUID } from "node:crypto";
import { homedir } from "node:os";
import path from "node:path";
import { test, type Browser, type Page } from "@playwright/test";
import { enlargeText, openDrafts, openResume, openReview, TWELVE_JOBS, WITHOUT_JOBS } from "./drafts";
import { addJobs, posting } from "./postings";

/** Screenshots are only for the eyes of a developer, so they stay outside the repository. */
const FOLDER = process.env["LG_SHOTS"] ?? path.join(homedir(), ".cache/labor-grimoire/shots");
const WIDTHS = [1440, 1024, 640];
const THEMES = ["light", "dark"] as const;
const JOBS = [
  "ben-carter-1",
  "hector-salinas-2",
  "ruben-castillo-1",
  "daniela-ortiz-1",
  "sofia-ramirez-1",
  "alicia-mendoza-2",
  "mariana-lopez-2",
];
const LANGUAGES = [
  ["en", "en-US"],
  ["es", "es-MX"],
] as const;

interface Look {
  readonly width: number;
  readonly theme: (typeof THEMES)[number];
  readonly locale?: string;
  /** A tall window shows more of a page that scrolls inside it. */
  readonly height?: number;
}

/** Takes one screenshot of a page that `prepare` opened. */
async function shoot(
  browser: Browser,
  name: string,
  { width, theme, locale = "en-US", height = 900 }: Look,
  prepare: (page: Page) => Promise<unknown>,
): Promise<void> {
  const context = await browser.newContext({ colorScheme: theme, locale, viewport: { width, height } });
  const page = await context.newPage();
  await prepare(page);
  await page.screenshot({ path: path.join(FOLDER, `${name}.png`), fullPage: true });
  await context.close();
}

/** Opens the list with some jobs of several people. */
async function openJobs(page: Page): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=mariana-lopez`);
  await addJobs(page, id, JOBS.map(posting));
  // A narrow window has the navigation behind a button.
  const menu = page.locator("header button[aria-expanded]");
  if (await menu.isVisible()) await menu.click();
  await page.getByRole("button", { name: "Vacantes", exact: true }).click();
  await page.getByRole("grid").waitFor();
}

for (const width of WIDTHS) {
  for (const theme of THEMES) {
    const look = `${String(width)}-${theme}`;
    for (const [language, locale] of LANGUAGES) {
      test(`start ${look} ${language}`, ({ browser }) =>
        shoot(browser, `start-${look}-${language}`, { width, theme, locale }, (page) => page.goto("/")));

      test(`review ${look} ${language}`, ({ browser }) =>
        shoot(browser, `review-${look}-${language}`, { width, theme, locale }, async (page) => {
          await openReview(page);
          await page.getByRole("article").first().getByRole("textbox").first().focus();
        }));

      test(`profile ${look} ${language}`, ({ browser }) =>
        shoot(
          browser,
          `profile-${look}-${language}`,
          { width, theme, locale, height: 1800 },
          async (page) => {
            const person = language === "es" ? "mariana-lopez" : "ben-carter";
            await page.goto(`/?person=${person}`);
            await page.getByRole("textbox").first().waitFor();
          },
        ));
    }

    test(`jobs ${look}`, ({ browser }) =>
      shoot(browser, `jobs-${look}`, { width, theme, locale: "es-MX" }, (page) => openJobs(page)));

    test(`job ${look}`, ({ browser }) =>
      shoot(browser, `job-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        await openJobs(page);
        await page.getByRole("grid").getByRole("row").nth(1).click();
        await page.getByRole("article").waitFor();
      }));

    test(`pair ${look}`, ({ browser }) =>
      shoot(browser, `pair-${look}`, { width, theme, locale: "es-MX", height: 1800 }, async (page) => {
        await page.goto("/?person=daniela-ortiz");
        await page.getByRole("button", { name: "Idiomas", exact: true }).click();
        await page.getByRole("menuitem", { name: "Los dos lado a lado" }).click();
      }));

    test(`missing ${look}`, ({ browser }) =>
      shoot(browser, `missing-${look}`, { width, theme }, async (page) => {
        await page.goto("/?person=daniela-ortiz");
        await page.getByRole("button", { name: "Languages", exact: true }).click();
        await page.getByRole("menuitem", { name: "Both side by side" }).click();
        await page.getByRole("combobox", { name: "Lines on the page" }).click();
        await page.getByRole("option", { name: /Without English/u }).click();
      }));

    test(`without jobs ${look}`, ({ browser }) =>
      shoot(browser, `without-jobs-${look}`, { width, theme }, (page) => openResume(page, WITHOUT_JOBS)));

    test(`twelve jobs ${look}`, ({ browser }) =>
      shoot(browser, `twelve-jobs-${look}`, { width, theme }, (page) => openResume(page, TWELVE_JOBS)));

    test(`large text ${look}`, ({ browser }) =>
      shoot(browser, `large-text-${look}`, { width, theme, locale: "es-MX" }, async (page) => {
        await enlargeText(page);
        await openReview(page);
      }));

    test(`bring ${look}`, ({ browser }) =>
      shoot(browser, `bring-${look}`, { width, theme }, async (page) => {
        await page.goto("/?person=ben-carter");
        await page.getByRole("button", { name: "Bring in a CV" }).click();
        await page.getByRole("dialog").waitFor();
      }));

    test(`drafts ${look}`, ({ browser }) => shoot(browser, `drafts-${look}`, { width, theme }, openDrafts));

    test(`pieces ${look}`, ({ browser }) =>
      shoot(browser, `pieces-${look}`, { width, theme }, (page) => page.goto("/#pieces")));
  }
}
