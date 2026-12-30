import { randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { openAgain } from "./again";
import { openDrafts } from "./drafts";

const field = (page: Page, name: string): Locator => page.getByRole("textbox", { name, exact: true });
const job = (page: Page, name: string): Locator => page.getByRole("article", { name, exact: true });
const lines = (list: Locator, name = "What you did"): Locator => list.getByRole("textbox", { name });

/** The texts of some fields, from the top of the page to its end. */
const texts = (fields: Locator): Promise<string[]> =>
  fields.evaluateAll((all) => all.map((one) => (one as HTMLTextAreaElement).value));

/** Opens a page that keeps its core after a reload. */
async function open(page: Page, query = ""): Promise<string> {
  const id = randomUUID();
  await page.goto(`/?page=${id}${query}`);
  if (!query.includes("person=")) await page.getByRole("button", { name: "Start without a CV" }).click();
  await expect(field(page, "Your name")).toBeVisible();
  return id;
}

test("a person writes a job with the keyboard only, and it is still there after a reload", async ({
  page,
}) => {
  await open(page);
  await field(page, "Your name").fill("Elena Prado");
  await page.keyboard.press("Enter");
  await expect(field(page, "Email")).toBeFocused();
  await page.getByRole("button", { name: "Add a job" }).press("Enter");
  await expect(field(page, "Your position")).toBeFocused();
  for (const text of [
    "Cashier",
    "Tienda Luna",
    "Puebla",
    "Served 200 customers a day",
    "Closed the register",
  ]) {
    await page.keyboard.type(text);
    await page.keyboard.press("Enter");
  }
  const written = lines(job(page, "Cashier"));
  await expect(written).toHaveCount(3);
  await expect(written.nth(2)).toBeFocused();
  await page.keyboard.press("Backspace");
  await expect(written).toHaveCount(2);
  await expect(written.nth(1)).toBeFocused();
  await openAgain(page);
  await expect(field(page, "Your name")).toHaveValue("Elena Prado");
  await expect(field(page, "Company")).toHaveValue("Tienda Luna");
  await expect(field(page, "City")).toHaveValue("Puebla");
  expect(await texts(written)).toEqual(["Served 200 customers a day", "Closed the register"]);
});

test("undo takes back one text, and a removed line comes back", async ({ page }) => {
  await open(page, "&person=ben-carter");
  const name = field(page, "Your name");
  await name.press("End");
  await page.keyboard.type(" Jr.");
  await expect(name).toHaveValue("Ben Carter Jr.");
  await page.keyboard.press("Control+z");
  await expect(name).toHaveValue("Ben Carter");
  await page.keyboard.press("Control+Shift+Z");
  await expect(name).toHaveValue("Ben Carter Jr.");

  const all = lines(job(page, "Junior web developer"));
  const before = await texts(all);
  await all.first().fill("");
  await expect(all).toHaveCount(3);
  await page.keyboard.press("Tab");
  await expect(all).toHaveCount(2);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(all).toHaveCount(3);
  expect(await texts(all)).toEqual(before);
});

test("a line moves with the keyboard, also to the next job, and keeps the caret", async ({ page }) => {
  await open(page, "&person=ben-carter");
  const from = lines(job(page, "Full stack developer"));
  const to = lines(job(page, "Junior web developer"));
  const [first = "", second = ""] = await texts(from);
  const count = await from.count();
  await from.first().press("ControlOrMeta+Home");
  await page.keyboard.press("Alt+ArrowDown");
  await expect(from.first()).toHaveValue(second);
  await expect(from.nth(1)).toHaveValue(first);
  await expect(from.nth(1)).toBeFocused();
  for (let step = 1; step < count; step += 1) {
    await page.keyboard.press("Alt+ArrowDown");
    if (step < count - 1) await expect(from.nth(step + 1)).toHaveValue(first);
  }
  await expect(to.first()).toHaveValue(first);
  await expect(to.first()).toBeFocused();
  await expect(from).toHaveCount(count - 1);
  await page.keyboard.type("X");
  await expect(to.first()).toHaveValue(`X${first}`);
});

test("the pointer moves a line to another job, and Escape leaves it where it was", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 1800 });
  await open(page, "&person=ben-carter");
  const from = lines(job(page, "Full stack developer"));
  const to = lines(job(page, "Junior web developer"));
  const [moved = ""] = await texts(from);
  const count = await from.count();

  const hold = async (): Promise<void> => {
    await from.first().hover();
    const line = job(page, "Full stack developer").getByRole("listitem").first();
    const handle = line.getByRole("button", { name: "Options" });
    await handle.hover();
    await page.mouse.down();
    const place = await to.nth(1).boundingBox();
    await page.mouse.move(place?.x ?? 0, (place?.y ?? 0) + 2, { steps: 6 });
    await expect(page.locator("[data-drop]")).toHaveCount(1);
  };
  await hold();
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(from).toHaveCount(count);

  await hold();
  await page.mouse.up();
  await expect(to.nth(1)).toHaveValue(moved);
  await expect(from).toHaveCount(count - 1);
  await expect(page.locator("[data-drop], [data-dragged]")).toHaveCount(0);
  await expect(page.getByRole("menu")).toHaveCount(0);
});

test("the menu of a line marks it as important, moves it and removes it", async ({ page }) => {
  await open(page, "&person=ben-carter");
  const skills = page.getByRole("region", { name: "Skills" });
  const all = lines(skills, "A skill");
  const [first = "", second = ""] = await texts(all);
  const count = await all.count();
  const choose = async (action: string): Promise<void> => {
    await skills.getByRole("listitem").first().getByRole("button", { name: "Options" }).click();
    await page.getByRole("menuitem", { name: action, exact: true }).click();
  };
  const star = skills.getByRole("listitem").first().getByRole("button", { pressed: true });
  const had = await star.count();
  await choose(had === 0 ? "Mark as important" : "Remove the important mark");
  await expect(star).toHaveCount(had === 0 ? 1 : 0);
  await choose("Move down");
  await expect(all.first()).toHaveValue(second);
  await expect(all.nth(1)).toHaveValue(first);
  await choose("Remove");
  await expect(all).toHaveCount(count - 1);
  await expect(all.first()).toHaveValue(first);
});

test("the dates of a job accept a year alone, and refuse half a year", async ({ page }) => {
  await open(page, "&person=ben-carter");
  const dates = job(page, "Junior web developer").getByRole("button", { name: /^Dates/u });
  await dates.click();
  const start = page.getByRole("dialog").getByRole("group", { name: "Start" });
  await start.getByRole("combobox").click();
  await page.getByRole("option", { name: "No month" }).click();
  await start.getByRole("textbox").fill("201");
  await page.keyboard.press("Tab");
  await expect(start.getByRole("alert")).toBeVisible();
  await expect(dates).toContainText("2017");
  await start.getByRole("textbox").fill("2016");
  await expect(start.getByRole("alert")).toHaveCount(0);
  await expect(dates).toContainText("2016");
  await page.getByRole("dialog").getByRole("combobox", { name: "End" }).click();
  await page.getByRole("option", { name: "Still going on" }).click();
  await expect(dates).toContainText("present");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(dates).toBeFocused();
});

test("a draft says where it comes from until the person confirms it", async ({ page }) => {
  await openDrafts(page);
  const confirm = page.getByRole("button", { name: "Confirm", exact: true });
  const all = page.getByRole("button", { name: "Confirm all" });
  await expect(page.getByText("From resume.json").first()).toBeVisible();
  const count = await confirm.count();
  await confirm.first().click();
  await expect(confirm).toHaveCount(count - 1);
  await all.click();
  await expect(all).toHaveCount(0);
  await expect(confirm).toHaveCount(0);
  await expect(page.getByText("From resume.json")).toHaveCount(0);
  await page.keyboard.press("Control+z");
  await expect(all).toBeVisible();
});

test("a note marks the two lines that look the same, and removes one", async ({ page }) => {
  await open(page, "&person=ben-carter");
  const all = lines(job(page, "Junior web developer"));
  const [first = ""] = await texts(all);
  await all.last().press("End");
  await page.keyboard.press("Enter");
  await page.keyboard.type(first);
  const note = page.getByRole("button", { name: "This looks like another line." });
  await note.click();
  await expect(note).toHaveAttribute("aria-pressed", "true");
  for (const line of [all.first(), all.last()])
    await expect(line).toHaveCSS("text-decoration-line", "underline");
  await page.getByRole("button", { name: "Remove this one" }).click();
  await expect(note).toHaveCount(0);
  await expect(all).toHaveCount(3);
});

test("a link needs the address of a page", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Add a link" }).click();
  await expect(field(page, "Name of the link")).toBeFocused();
  await page.keyboard.type("Portfolio");
  await field(page, "Your name").click();
  await expect(page.getByText("The link needs an address to be saved.")).toBeVisible();
  await field(page, "Name of the link").click();
  await page.keyboard.press("Enter");
  await page.keyboard.type("javascript:alert(1)");
  await expect(page.getByText("This is not a web address.")).toBeVisible();
  await field(page, "Address of the link").fill("example.com/elena");
  await expect(page.getByText("This is not a web address.")).toHaveCount(0);
  await field(page, "Your name").click();
  await openAgain(page);
  await expect(field(page, "Name of the link")).toHaveValue("Portfolio");
  await expect(field(page, "Address of the link")).toHaveValue("example.com/elena");
});

for (const theme of ["light", "dark"] as const) {
  test(`a page with drafts and notes is accessible in the ${theme} theme`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await openDrafts(page);
    const { violations } = await new AxeBuilder({ page }).analyze();
    expect(violations.map(({ id, nodes }) => [id, nodes.map(({ html }) => html)])).toEqual([]);
  });
}
