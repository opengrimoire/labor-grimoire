import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { enlargeText, openResume, openReview, TWELVE_JOBS, WITHOUT_JOBS } from "./drafts";
import { askTravel, prepareJobs } from "./forms";
import { addJobs, LONG_JOB, posting } from "./postings";
import { openSettings, showPage } from "./shell";

async function openTwoLanguages(page: Page): Promise<void> {
  await page.goto("/?person=daniela-ortiz");
  await page.getByRole("button", { name: "Languages", exact: true }).click();
  await page.getByRole("menuitem", { name: "Both side by side" }).click();
  await expect(page.getByRole("button", { name: "Only one language" })).toBeVisible();
}

/** Goes to a page. */
async function goTo(page: Page, name: RegExp): Promise<void> {
  await showPage(page, name);
}

async function openJobs(page: Page): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?person=ben-carter&page=${id}`);
  await addJobs(page, id, [posting("ben-carter-1"), LONG_JOB]);
  await goTo(page, /^(Jobs|Vacantes)$/u);
  await expect(page.getByRole("row")).toHaveCount(3);
}

async function openCompanies(page: Page): Promise<void> {
  await page.goto(`/?person=alicia-mendoza&page=${randomUUID()}`);
  await goTo(page, /^(Find|Buscar)$/u);
  await page.getByRole("searchbox").first().fill("https://jobs.lever.co/casa-nube");
  await page.getByRole("button", { name: /^(Follow|Seguir) /u }).click();
  await expect(page.getByRole("grid")).toBeVisible();
}

async function openRemote(page: Page): Promise<void> {
  await page.goto(`/?person=alicia-mendoza&page=${randomUUID()}`);
  await goTo(page, /^(Find|Buscar)$/u);
  await page.getByRole("button", { name: /^(Remote jobs|Vacantes remotas)$/u }).click();
  await page.getByRole("searchbox").fill("soporte");
  await page
    .getByRole("button", { name: /^(Search|Buscar)$/u })
    .last()
    .click();
  await expect(page.getByRole("grid")).toBeVisible();
}

/** The list with the bar of the selected jobs. */
async function openSelected(page: Page): Promise<void> {
  await openJobs(page);
  await page.getByRole("checkbox").nth(1).check();
  await expect(page.getByRole("button", { name: /^(Prepare|Preparar) 1$/u })).toBeVisible();
}

/** The job and its CV, side by side or one of them, as the window allows. */
async function openLongJob(page: Page): Promise<void> {
  await openJobs(page);
  await page.getByRole("row").nth(1).getByRole("gridcell").nth(1).click();
  await expect(page.getByRole("button", { name: /^(All jobs|Todas las vacantes)$/u })).toBeVisible();
}

/** Jobs with questions, a letter to finish and one job that was sent, on the page of the day. */
async function openToday(page: Page): Promise<void> {
  const id = randomUUID();
  await page.goto(`/?person=ben-carter&page=${id}`);
  await addJobs(page, id, [posting("ben-carter-1"), LONG_JOB]);
  await prepareJobs(page, id, await askTravel(page, id));
  await page.reload();
  await expect(page.getByRole("region", { name: /^(Questions|Preguntas)$/u })).toBeVisible();
}

async function openLetter(page: Page): Promise<void> {
  await openLongJob(page);
  await page.getByRole("button", { name: /^(Cover letter|Carta de presentación|Carta)$/u }).click();
  await expect(page.getByRole("button", { name: /^(Save the letter|Guardar la carta)$/u })).toBeVisible();
}

/** The part of the settings about the help of an AI, with the help on. */
async function openHelpSettings(page: Page): Promise<void> {
  await page.goto(`/?person=ben-carter&page=${randomUUID()}`);
  await openSettings(page, /^(AI help|Ayuda de IA)$/u);
  await page.getByRole("switch", { name: /^(Offer AI help|Ofrecer la ayuda de una IA)$/u }).click();
}

/** The part of the settings about the extension, with the steps to add it. */
async function openExtensionSettings(page: Page): Promise<void> {
  await page.goto(`/?person=ben-carter&page=${randomUUID()}`);
  await openSettings(page, /^(Browser extension|Extensión del navegador)$/u);
  await page.getByRole("button", { name: /^(Prepare the extension|Preparar la extensión)$/u }).click();
  await expect(page.getByText(/“(Developer mode|Modo de desarrollador)”/u)).toBeVisible();
}

const CASES: readonly (readonly [string, (page: Page) => Promise<unknown>])[] = [
  ["the first page", (page) => page.goto("/")],
  ["a person without jobs", (page) => openResume(page, WITHOUT_JOBS)],
  ["a person with 12 jobs and long names", (page) => openResume(page, TWELVE_JOBS)],
  ["a CV with open questions", openReview],
  ["a profile with two languages side by side", openTwoLanguages],
  ["a list with a very long job", openSelected],
  ["an application to a very long job", openLongJob],
  ["the jobs of a company", openCompanies],
  ["a search of remote jobs", openRemote],
  ["the page of the day", openToday],
  ["a letter", openLetter],
  ["the settings of the AI help", openHelpSettings],
  ["the settings of the extension", openExtensionSettings],
];

/** The elements whose text goes out of the window or out of their own box. */
function cutElements(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("button, h1, h2, h3, p, textarea, input")]
      .filter((element) => {
        const { left, right, width, height } = element.getBoundingClientRect();
        if (width <= 1 || height <= 1 || element.closest(".truncate")) return false;
        const isOutside = left < 0 || right > innerWidth + 1;
        return isOutside || element.scrollWidth > element.clientWidth + 1;
      })
      .map((element) => `${element.tagName} ${element.ariaLabel ?? element.textContent}`),
  );
}

/** The children that are wider than the grid around them, and so take the margin of the page. */
function wideChildren(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("main .grid")].flatMap((grid) => {
      const edge =
        grid.getBoundingClientRect().right - Number.parseFloat(getComputedStyle(grid).paddingRight);
      return [...grid.children]
        .filter((child) => {
          const { right, width } = child.getBoundingClientRect();
          const margin = Number.parseFloat(getComputedStyle(child).marginRight);
          return width > 1 && right + margin > edge + 1;
        })
        .map((child) => `${child.tagName} ${child.className} in ${grid.className}`);
    }),
  );
}

/** What axe finds that keeps a person from using the page. */
async function seriousProblems(page: Page): Promise<unknown[]> {
  const { violations } = await new AxeBuilder({ page }).analyze();
  return violations.filter(({ impact }) => impact === "serious" || impact === "critical");
}

/** Opens a hard case in windows of three widths, with text of the usual size and twice as large. */
function checkCase(name: string, open: (page: Page) => Promise<unknown>): void {
  for (const isLarge of [false, true]) {
    test(`${name} fits in every window${isLarge ? ", with text at 200%" : ""}`, async ({ page }) => {
      // axe reads the page four times, and a long page takes it some seconds each time.
      test.slow();
      if (isLarge) await enlargeText(page);
      await open(page);
      for (const width of [1440, 1024, 640]) {
        await page.setViewportSize({ width, height: 900 });
        expect(await cutElements(page), String(width)).toEqual([]);
        expect(await wideChildren(page), String(width)).toEqual([]);
        expect(await seriousProblems(page), String(width)).toEqual([]);
      }
      await page.emulateMedia({ colorScheme: "dark" });
      await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
      expect(await seriousProblems(page), "the dark theme").toEqual([]);
    });
  }
}

for (const [name, open] of CASES) checkCase(name, open);

// Spanish words are longer, and a row that fits in English can be too wide.
test.describe("in Spanish", () => {
  test.use({ locale: "es-MX" });
  checkCase("a list with a very long job", openSelected);
  checkCase("an application to a very long job", openLongJob);
  checkCase("the jobs of a company", openCompanies);
  checkCase("a search of remote jobs", openRemote);
  checkCase("the page of the day", openToday);
  checkCase("a letter", openLetter);
  checkCase("the settings of the AI help", openHelpSettings);
  checkCase("the settings of the extension", openExtensionSettings);
});
