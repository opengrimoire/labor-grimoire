import { writeFile } from "node:fs/promises";
import type { Page } from "@playwright/test";
import type { Desk, OpenPopup } from "./desk.ts";
import { expect, test } from "./fixtures.ts";
import { formPage, preparedJob, type PreparedJob } from "./jobs.ts";

const FILL = "Fill this form";

/** Keeps a picture of the popup when somebody wants to look at it. */
async function picture(popup: OpenPopup, name: string): Promise<void> {
  const folder = process.env["POPUP_PICTURES"];
  if (folder !== undefined) await writeFile(`${folder}/${name}.png`, await popup.picture());
}

async function openForm(desk: Desk, name = "workable.html"): Promise<{ page: Page; job: PreparedJob }> {
  const { address, pages } = formPage(name);
  const page = await desk.visit(address, pages);
  return { page, job: await preparedJob(desk) };
}

/** Goes from the press on the button of the extension to the fill. */
async function startFill(desk: Desk, page: Page, job: PreparedJob): Promise<OpenPopup> {
  const popup = await desk.press(page);
  await popup.shows("Fill th");
  if (!(await popup.text()).includes("Application of this form"))
    await popup.press("Fill the form of this page");
  await popup.choose(job.title);
  expect(await popup.shows("Undo cannot take that back.")).toContain(job.title);
  await popup.press(FILL);
  return popup;
}

/** How many fields of the page have the line of a pencil. */
function marks(page: Page): Promise<number> {
  return page.evaluate(
    () => [...document.querySelectorAll<HTMLElement>("*")].filter((one) => one.style.boxShadow !== "").length,
  );
}

test("a form is filled, confirmed and undone from the popup", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  await page.getByLabel("First name").fill("Benjamin");
  await page.getByLabel("Last name").fill("Carter Lee");
  const popup = await startFill(desk, page, job);
  await popup.shows("Filled:");
  await picture(popup, "filled");
  const shown = await popup.shows("To confirm: 2");
  expect(shown).toContain("The field has something else.");
  expect(shown).not.toContain("ben.carter@example.com");
  await popup.press(shown.match(/Filled: \d+/u)?.[0] ?? "");
  await popup.shows("ben.carter@example.com");
  await picture(popup, "filled-open");
  await expect(page.getByLabel("First name")).toHaveValue("Benjamin");
  expect(await marks(page)).toBeGreaterThan(0);

  // A row moves the page to its field, and the popup stays.
  await popup.press("What are your salary expectations for this position?");
  await expect(page.getByLabel(/salary expectations/u)).toBeFocused();

  // The second press does not wait for the first.
  await popup.press("Use the answer for: First name");
  await popup.press("Use the answer for: Last name");
  await expect(page.getByLabel("First name")).toHaveValue("Ben");
  await expect(page.getByLabel("Last name")).toHaveValue("Carter");
  await expect.poll(() => popup.text()).not.toContain("To confirm");

  await popup.press("Undo");
  await popup.shows("The form has what it had before.");
  await picture(popup, "undone");
  await expect(page.getByLabel("First name")).toHaveValue("Benjamin");
  await expect(page.getByLabel("Email")).toHaveValue("");
  expect(await marks(page)).toBe(0);
  expect(await page.evaluate(() => (globalThis as unknown as { submits: number }).submits)).toBe(0);
});

test("a popup that opens during a fill shows how it ends", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  const first = await startFill(desk, page, job);
  await first.close();
  const second = await desk.press(page);
  await second.shows("Filled:");
  await expect(page.getByLabel("Email")).toHaveValue("ben.carter@example.com");
  expect(await marks(page)).toBeGreaterThan(0);
  await second.close();
  await expect.poll(() => marks(page)).toBe(0);
  await expect(page.getByLabel("Email")).toHaveValue("ben.carter@example.com");
});

test("a popup that closes during a fill leaves the answers and no marks", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  const popup = await startFill(desk, page, job);
  await popup.close();
  await expect.poll(() => marks(page)).toBeGreaterThan(0);
  await expect.poll(() => marks(page), { timeout: 15_000 }).toBe(0);
  await expect(page.getByLabel("Email")).toHaveValue("ben.carter@example.com");
});

test("a page without a form says so", async ({ desk }) => {
  const address = "https://empty.example/apply";
  const page = await desk.visit(address, { [address]: "<!doctype html><title>Soon</title>" });
  const job = await preparedJob(desk);
  const popup = await startFill(desk, page, job);
  const shown = await popup.shows("This page shows no form that the extension can fill.");
  expect(shown).toContain("paste it in Labor Grimoire");
  await picture(popup, "no-form");
});
