import { writeFile } from "node:fs/promises";
import type { Page } from "@playwright/test";
import type { Desk, OpenPopup } from "./desk.ts";
import { expect, test } from "./fixtures.ts";
import { fillFromPopup, formPage, preparedJob, type PreparedJob } from "./jobs.ts";

const OTHER_JOB =
  "Baker\n\nCompany: Roble Bakery\nLocation: Austin, Texas\n\nRequirements\n- Two years of experience with sourdough\n- Work on weekends\n";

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
  const popup = await fillFromPopup(desk, page, job.title);
  await popup.shows("Filled in:");
  await picture(popup, "filled");
  const shown = await popup.shows("To confirm: 2");
  expect(shown).toContain("The field has something else.");
  expect(shown).not.toContain("ben.carter@example.com");
  await popup.press(shown.match(/Filled in: \d+/u)?.[0] ?? "");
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
  // This page draws the name of the file in place of its field.
  expect(await popup.shows("except for these fields")).toContain("Resume");
  await picture(popup, "undone");
  await expect(page.getByLabel("First name")).toHaveValue("Benjamin");
  await expect(page.getByLabel("Email")).toHaveValue("");
  expect(await marks(page)).toBe(0);
});

test("a form is filled, confirmed and undone with the keyboard only", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  await page.getByLabel("First name").fill("Benjamin");
  const popup = await desk.press(page);
  await popup.shows("Fill in the form on this page");
  const stops = [];
  for (const [name, then] of [
    ["Fill in the form on this page", job.title],
    [job.title, "Fill in this form"],
    ["Fill in this form", "To confirm: 1"],
    ["Use the answer for: First name", "Undo"],
    ["Undo", "except for these fields"],
  ] as const) {
    stops.push(...(await popup.pressWithKeys(name)));
    await popup.shows(then);
    // The next key goes on from where the person was, not from the top.
    expect((await popup.focused()).isPage, `after ${name}`).toBe(false);
  }
  expect(stops.filter((stop) => stop.name === "" || (!stop.isPage && !stop.isSeen))).toEqual([]);
  await expect(page.getByLabel("First name")).toHaveValue("Benjamin");
});

test("an undo names the field that the page does not give back", async ({ desk }) => {
  const { page, job } = await openForm(desk, "greenhouse.html");
  const popup = await fillFromPopup(desk, page, job.title);
  await popup.shows("Filled");
  await popup.press("Undo");
  const text = await popup.shows("except for these fields");
  expect(text).toContain("Resume/CV");
  expect(text).not.toContain("had before.");
  await expect(page.getByLabel("Email")).toHaveValue("");
});

test("a popup that opens during a fill shows how it ends", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  const first = await fillFromPopup(desk, page, job.title);
  await first.close();
  const second = await desk.press(page);
  await second.shows("Filled in:");
  await expect(page.getByLabel("Email")).toHaveValue("ben.carter@example.com");
  expect(await marks(page)).toBeGreaterThan(0);
  await second.close();
  await expect.poll(() => marks(page)).toBe(0);
  await expect(page.getByLabel("Email")).toHaveValue("ben.carter@example.com");
});

test("a popup that closes during a fill leaves the answers and no marks", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  const popup = await fillFromPopup(desk, page, job.title);
  await popup.close();
  await expect.poll(() => marks(page)).toBeGreaterThan(0);
  await expect.poll(() => marks(page), { timeout: 15_000 }).toBe(0);
  await expect(page.getByLabel("Email")).toHaveValue("ben.carter@example.com");
});

test("a page without a form says so", async ({ desk }) => {
  const address = "https://empty.example/apply";
  const page = await desk.visit(address, { [address]: "<!doctype html><title>Soon</title>" });
  const job = await preparedJob(desk);
  const popup = await fillFromPopup(desk, page, job.title);
  const shown = await popup.shows("This page shows no form that the extension can fill in.");
  expect(shown).toContain("paste it in Labor Grimoire");
  await picture(popup, "no-form");
});

test("an answer from a page helps in the form of another job", async ({ desk }) => {
  const { page, job } = await openForm(desk);
  const other = await desk.ask("add_job", { text: OTHER_JOB });
  expect(other).toMatchObject({ view: { about: { title: "Baker" } } });
  const popup = await fillFromPopup(desk, page, job.title);
  await popup.shows("Filled in:");
  await popup.close();

  const yes = page.getByRole("radiogroup").getByText("Yes", { exact: true });
  await yes.click();
  await page.getByLabel(/salary expectations/u).fill("25000");
  const again = await desk.press(page);
  await again.shows("It can help in other forms.");
  await picture(again, "keep");
  await expect(
    again.press("Keep the answer for other forms: What are your salary expectations for this position?"),
  ).rejects.toThrow();
  await again.press("Keep the answer for other forms: Do you have a forklift license?");
  await again.shows("Answered on the page, and kept for other forms.");
  await picture(again, "kept");

  await page.reload();
  const next = await fillFromPopup(desk, page, "Baker");
  await next.shows("To confirm");
  await expect(page.getByRole("radiogroup").getByRole("radio", { checked: true })).toHaveCount(0);
  await next.press("Use the answer for: Do you have a forklift license?");
  await expect(page.locator("#CA_1_1")).toBeChecked();
  // Its row closes with the other filled ones, and only its name stays. Other questions can still wait.
  await expect.poll(() => next.text()).toMatch(/Filled in: \d+\n+[^\n]*Do you have a forklift license\?/u);
  await expect(next.press("Use the answer for: Do you have a forklift license?")).rejects.toThrow();
});
