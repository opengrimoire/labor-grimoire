import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { askCore } from "./forms";
import { addJobs } from "./postings";
import { openSettings, showPage } from "./shell";

const JOB = ["Backend developer", "Company: Marrow Pay", "", "Requirements", "- Experience with Python"].join(
  "\n",
);
const LATER_JOB = JOB.replace("Marrow Pay", "Tidewater Labs");

const button = (page: Page | Locator, name: string): Locator =>
  page.getByRole("button", { name, exact: true });
const data = (page: Page): Locator => page.getByRole("region", { name: "Your data" });
/** The question over the settings. */
const dialog = (page: Page): Locator =>
  page.getByRole("dialog", { name: /\?$|^Some things are still there$/u });

async function showData(page: Page): Promise<void> {
  await openSettings(page, "Your data");
  await expect(data(page)).toBeVisible();
}

async function pick(page: Page, list: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: list }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
  await expect(page.getByRole("combobox", { name: list })).toContainText(option);
}

/** The page of the interface goes away and comes back. */
async function loadedAgain(page: Page, act: () => Promise<void>): Promise<void> {
  const loaded = page.waitForEvent("load");
  await act();
  await loaded;
}

test("a backup brings back the data of its day, after a question", async ({ page }) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  await showData(page);
  await button(data(page), "Restore a backup").click();
  await expect(data(page).getByRole("alert")).toContainText("The app cannot read the file.");

  await button(data(page), "Save a backup").click();
  await expect(data(page).getByRole("status")).toHaveText(/^Saved as Labor Grimoire .*\.sqlite$/u);
  await askCore(page, id, "add_job", { text: LATER_JOB });
  await button(data(page), "Restore a backup").click();
  await expect(dialog(page)).toContainText("It has the profile of Ben Carter, and 1 job.");
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);

  await button(dialog(page), "Cancel").click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(button(data(page), "Restore a backup")).toBeFocused();
  expect(await askCore(page, id, "jobs", {})).toMatchObject({ jobs: [{}, {}] });

  await button(data(page), "Restore a backup").click();
  await loadedAgain(page, () => button(dialog(page), "Replace everything").click());
  await showPage(page, "Jobs");
  await expect(page.getByRole("grid")).toContainText("Marrow Pay");
  await expect(page.getByRole("grid")).not.toContainText("Tidewater Labs");
});

test("everything goes away only after a question, and the app begins again", async ({ page }) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  await openSettings(page, "Documents");
  await pick(page, "Page size", "A4");
  await showData(page);
  await button(data(page), "Delete everything").click();
  await expect(dialog(page)).toContainText("You cannot undo this.");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  expect(await askCore(page, id, "jobs", {})).toMatchObject({ jobs: [{}] });

  await button(data(page), "Delete everything").click();
  await loadedAgain(page, () => button(dialog(page), "Delete everything").click());
  expect(await askCore(page, id, "jobs", {})).toMatchObject({ jobs: [] });
  await openSettings(page, "Documents");
  await expect(page.getByRole("combobox", { name: "Page size" })).toContainText("The usual size");
  await expect(page.getByRole("combobox", { name: /^Your country/u })).toContainText("Not chosen");
});

test("what could not be deleted is said before the app begins again", async ({ page }) => {
  await page.goto("/");
  await showData(page);
  await page.route("**/core", async (route) => {
    const isDeleting = route.request().postData()?.includes("delete_everything") ?? false;
    if (isDeleting) await route.fulfill({ json: ["key", "extension"] });
    else await route.fallback();
  });
  await button(data(page), "Delete everything").click();
  await button(dialog(page), "Delete everything").click();
  await expect(dialog(page).getByRole("listitem")).toHaveCount(2);
  await loadedAgain(page, () => button(dialog(page), "Continue").click());
});

test("an app that keeps nothing offers no backup", async ({ page }) => {
  await page.goto("/?not_kept=full");
  await showData(page);
  await expect(button(data(page), "Delete everything")).toBeVisible();
  await expect(button(data(page), "Save a backup")).toHaveCount(0);
  await expect(button(data(page), "Restore a backup")).toHaveCount(0);
});

test("the page size and the days before a reminder change the applications", async ({ page }) => {
  const id = randomUUID();
  await page.goto(`/?page=${id}&person=ben-carter`);
  await addJobs(page, id, [JOB]);
  const { jobs } = (await askCore(page, id, "jobs", {})) as { jobs: { id: string }[] };
  const [job] = jobs;
  if (!job) throw new Error("no job");
  const height = async (): Promise<number> => {
    const { pages } = (await askCore(page, id, "cv", { id: job.id })) as {
      pages: { width: number; height: number }[];
    };
    const [first] = pages;
    if (!first) throw new Error("no page");
    return first.height / first.width;
  };
  await openSettings(page, "Documents");
  await pick(page, "Page size", "Letter");
  const letter = await height();
  await pick(page, "Page size", "A4");
  expect(await height()).toBeGreaterThan(letter);
  await page.reload();
  await openSettings(page, "Documents");
  await expect(page.getByRole("combobox", { name: "Page size" })).toContainText("A4");
  await openSettings(page, "General");
  await pick(page, "Remind me to follow up", "14 days after I apply");
  expect(await askCore(page, id, "preferences", {})).toMatchObject({ paper: "a4", interval: 14 });
});

test("the settings say what the app contacts, and show the licenses of its parts", async ({ page }) => {
  await page.goto("/");
  await openSettings(page, "Connections");
  const hosts = page.getByRole("region", { name: "Connections" });
  await expect(hosts).toContainText("boards-api.greenhouse.io");
  await expect(hosts).toContainText("himalayas.app");

  await openSettings(page, "About");
  const about = page.getByRole("region", { name: "About" });
  await expect(about.getByRole("link", { name: "Source code" })).toBeVisible();
  await button(about, "Licenses and credits").click();
  await expect(about).toContainText("GNU AFFERO GENERAL PUBLIC LICENSE", { timeout: 30_000 });
  await pick(page, "Part of the app", "Source Sans 3");
  await expect(about).toContainText("SIL OPEN FONT LICENSE");
  await about.getByRole("combobox", { name: "Part of the app" }).click();
  await page.getByRole("option", { name: /^svelte /u }).click();
  await expect(about).toContainText("Permission is hereby granted");
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
});
