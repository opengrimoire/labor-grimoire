import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";

const BOARD = "https://jobs.lever.co/casa-nube";
const field = (page: Page): Locator =>
  page.getByRole("searchbox", { name: "Company name, or a link to its jobs" });
const followed = (page: Page): Locator => page.getByRole("list", { name: "Companies that you follow" });
const rows = (page: Page): Locator => page.getByRole("grid", { name: "Your companies" }).locator("tbody tr");
const found = (page: Page): Locator => page.getByRole("grid", { name: "Remote jobs" }).locator("tbody tr");

/** Opens "Find" as a person who lives in Mexico. */
async function open(page: Page): Promise<void> {
  await page.goto(`/?page=${randomUUID()}&person=alicia-mendoza`);
  await page.getByRole("button", { name: "Find", exact: true }).click();
  await expect(field(page)).toBeVisible();
}

async function follow(page: Page, link: string): Promise<void> {
  await field(page).fill(link);
  await page.getByRole("button", { name: /^Follow / }).click();
}

async function choose(page: Page, label: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

test("a company is found by its name without a request to any site", async ({ page }) => {
  await open(page);
  await field(page).fill("zzzz no company");
  await expect(page.getByText("The list has no company with this name.")).toBeVisible();
  await field(page).fill("bit");
  await expect(
    page.getByRole("list", { name: "Companies with this name" }).getByRole("listitem").first(),
  ).toBeVisible();
  await expect(followed(page)).toHaveCount(0);
});

test("a followed company shows its open jobs in the country of the person", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue("");
  await expect(followed(page)).toContainText("4 jobs");
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText("Panadera de turno matutino");
  await page.getByRole("button", { name: "Also show 1 job that does not name a country" }).click();
  await expect(rows(page)).toHaveCount(3);
  await choose(page, "Country", "Any country");
  await expect(rows(page)).toHaveCount(4);
  await page.getByRole("checkbox", { name: "Remote" }).click();
  await expect(rows(page)).toHaveCount(1);
  await page.getByRole("searchbox", { name: "Search in these jobs" }).fill("panadera");
  await expect(page.getByText("No jobs match these filters.")).toBeVisible();
  await page.getByRole("button", { name: "Show all jobs" }).click();
  await expect(rows(page)).toHaveCount(4);
  await choose(page, "Language", "Español");
  await expect(rows(page)).toHaveCount(3);
});

test("the next company can be written while the first one is stored", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await field(page).fill("https://jobs.lever.co/nube-lenta");
  await expect(followed(page)).toContainText("4 jobs");
  await page.getByRole("button", { name: /^Follow / }).click();
  await expect(followed(page).getByRole("listitem")).toHaveCount(2);
  await expect(field(page)).toHaveValue("");
});

test("a job of a company is saved from its site, and opens from the same button", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await page.getByRole("button", { name: "Save Panadera de turno matutino" }).click();
  const saved = page.getByRole("button", { name: "Open Panadera de turno matutino" });
  await expect(saved).toBeFocused();
  await saved.press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toContainText("Panadera de turno matutino");
  await page.getByRole("button", { name: "Find" }).first().click();
  await expect(rows(page)).toHaveCount(2);
  // Undo takes the job away, and the person stays where it was saved.
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("button", { name: "Save Panadera de turno matutino" })).toBeVisible();
});

test("a job that is closed at its site says so in its row", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await page.getByRole("button", { name: "Save Agente de atención a clientes" }).click();
  await expect(rows(page).nth(1)).toContainText("This job is closed.");
});

test("a site that wants a pause is no company without jobs", async ({ page }) => {
  await open(page);
  await follow(page, "https://jobs.lever.co/nube-lenta");
  await expect(followed(page)).toContainText("Its site asks to wait.");
  await expect(followed(page)).not.toContainText("No open jobs");
});

test("a company goes away, and undo from another page brings it back", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await expect(followed(page)).toContainText("4 jobs");
  await followed(page)
    .getByRole("button", { name: /^Options for / })
    .click();
  await page.getByRole("menuitem", { name: "Stop following" }).click();
  await expect(followed(page)).toHaveCount(0);
  await expect(field(page)).toBeFocused();
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(followed(page)).toContainText("4 jobs");
});

test("the search asks the open board only when the person presses, and says from where a job can be done", async ({
  page,
}) => {
  await open(page);
  await page.getByRole("button", { name: "Remote jobs" }).click();
  await expect(page.getByRole("combobox", { name: "Where you would work" })).toContainText("Mexico");
  await page.getByRole("searchbox", { name: "Kind of work" }).fill("soporte");
  await expect(found(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(found(page).first()).toContainText("Remote, open to");
  await expect(page.getByRole("link", { name: "Himalayas" }).first()).toBeVisible();
  await expect(found(page)).toHaveCount(2);
  await page.getByRole("button", { name: "Show more" }).click();
  await expect(page.getByText("These are all the jobs.")).toBeFocused();
  await page.getByRole("button", { name: /^Save Agente de soporte/ }).click();
  await expect(page.getByRole("button", { name: /^Open Agente de soporte/ })).toBeVisible();
});

test("a search that finds nothing at its site says why, and can be tried again", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Remote jobs" }).click();
  await page.getByRole("searchbox", { name: "Kind of work" }).fill("nada");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});

test("both parts have no problem of access", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await expect(rows(page)).toHaveCount(2);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.getByRole("button", { name: "Remote jobs" }).click();
  await page.getByRole("searchbox", { name: "Kind of work" }).fill("soporte");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(found(page).first()).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

test("each job shows one link to its source at any width", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  for (const width of [1440, 1024, 640]) {
    await page.setViewportSize({ width, height: 900 });
    await expect(rows(page).first().getByRole("link", { name: "Lever" })).toHaveCount(1);
  }
});

test("a search that its site refuses speaks about the search, and can be asked again", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Remote jobs" }).click();
  await page.getByRole("searchbox").fill("nada");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(page.getByText("The site did not give its jobs. Try again later.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});

test("the companies with jobs in the country of the person are one press away", async ({ page }) => {
  await open(page);
  const show = page.getByRole("button", { name: "Companies that had jobs in Mexico" });
  await show.click();
  const here = page.getByRole("list", { name: "Companies that had jobs in Mexico" });
  await expect(here.getByRole("listitem")).toHaveCount(40);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
  await page.getByRole("button", { name: "Show more" }).click();
  await expect(here.getByRole("listitem")).toHaveCount(80);
  const second = here.getByRole("listitem").nth(1);
  await second.getByRole("button").click();
  await expect(second).toContainText("Following");
  await expect(second).toBeFocused();
  // A name in the field is another question, and the list comes back when the field is empty.
  await field(page).fill("bosch");
  await expect(here).toHaveCount(0);
  await expect(page.getByRole("list", { name: "Companies with this name" })).toContainText(
    "had jobs in Mexico",
  );
  await field(page).fill("");
  await expect(here).toBeVisible();
  await show.click();
  await expect(here).toHaveCount(0);
});

test("a link that writes the name of a board in another way finds the same company", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await expect(followed(page)).toContainText("4 jobs");
  await field(page).fill("https://jobs.lever.co/Casa-Nube");
  await expect(page.getByText("Following", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Follow / })).toHaveCount(0);
});

test("the jobs of the companies count as seen only when they show", async ({ page }) => {
  await open(page);
  await follow(page, BOARD);
  await expect(followed(page)).toContainText("4 jobs");
  await page.getByRole("button", { name: "Remote jobs" }).click();
  const asked: string[] = [];
  page.on("request", (request) => {
    if (request.postData()?.includes('"command":"find"') === true) asked.push(request.url());
  });
  // Leaving the page and coming back starts it again.
  await page.getByRole("button", { name: "Profile", exact: true }).click();
  await page.getByRole("button", { name: "Find", exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Where you would work" })).toBeVisible();
  expect(asked).toEqual([]);
  await page.getByRole("button", { name: "Your companies" }).click();
  await expect(rows(page)).toHaveCount(2);
  expect(asked.length).toBeGreaterThan(0);
});
